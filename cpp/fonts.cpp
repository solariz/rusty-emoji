#include "fonts.h"

#include "paint.h"

#include <QApplication>
#include <QElapsedTimer>
#include <QFontDatabase>
#include <QFontMetrics>
#include <QSet>
#include <QWidget>

#include <thread>
#include <utility>
#include <vector>

// From fontconfig.h. Its development package is no dependency of ours.
extern "C" {
struct FcConfig;
struct FcPattern;
struct FcCharSet;
struct FcFontSet {
    int count;
    int capacity;
    FcPattern **fonts;
};

int FcInit(void);
FcConfig *FcInitLoadConfig(void);
FcConfig *FcConfigCreate(void);
int FcConfigParseAndLoad(FcConfig *config, const unsigned char *file, int complain);
int FcConfigParseAndLoadFromMemory(FcConfig *config, const unsigned char *xml, int complain);
int FcConfigBuildFonts(FcConfig *config);
int FcConfigSetCurrent(FcConfig *config);
void FcConfigDestroy(FcConfig *config);
FcFontSet *FcConfigGetFonts(FcConfig *config, int set);
int FcConfigSubstitute(FcConfig *config, FcPattern *pattern, int kind);
void FcDefaultSubstitute(FcPattern *pattern);
FcPattern *FcPatternCreate(void);
void FcPatternDestroy(FcPattern *pattern);
int FcPatternAddString(FcPattern *pattern, const char *object, const unsigned char *text);
int FcPatternAddBool(FcPattern *pattern, const char *object, int value);
int FcPatternGetString(const FcPattern *pattern, const char *object, int index, unsigned char **text);
int FcPatternGetCharSet(const FcPattern *pattern, const char *object, int index, FcCharSet **set);
int FcCharSetHasChar(const FcCharSet *set, uint32_t character);
FcFontSet *FcFontSort(FcConfig *config, FcPattern *pattern, int trim, FcCharSet **set, int *result);
void FcFontSetDestroy(FcFontSet *set);
}

namespace {

constexpr int SystemFonts = 0; // FcSetSystem
constexpr int MatchPattern = 0; // FcMatchPattern

// What our own texts consist of. A font without these, such as one for symbols, does not get far alone.
constexpr char32_t OwnCharacters[] = U"AZaz09ÄÖÜäöüß…";

QByteArray s_interface; // the family
QByteArray s_newFolders; // where it is, if Rust does not know that yet
bool s_hasAll = false; // Qt knows every font, so there is nothing to add
bool s_allowed = false;
bool s_searching = false;
QList<QByteArray> s_families; // those that were added
QSet<char32_t> s_seen; // has a font, or there is none
QSet<char32_t> s_missing;
std::vector<std::function<void()>> s_waiting;

const unsigned char *bytes(const QByteArray &text)
{
    return reinterpret_cast<const unsigned char *>(text.constData());
}

bool hasCharacter(const FcPattern *font, char32_t character)
{
    FcCharSet *set = nullptr;
    return FcPatternGetCharSet(font, "charset", 0, &set) == 0 && FcCharSetHasChar(set, character);
}

QByteArray text(const FcPattern *font, const char *object)
{
    unsigned char *value = nullptr;
    if (FcPatternGetString(font, object, 0, &value) != 0)
        return {};
    return reinterpret_cast<const char *>(value);
}

QByteArray escaped(const QByteArray &text)
{
    return QString::fromUtf8(text).toHtmlEscaped().toUtf8();
}

// The user's settings for all fonts, such as hinting, but only these families. Without folders, it looks
// into all of them. Without settings, it reads all files with settings, which takes three times as long.
FcConfig *configFor(const QList<QByteArray> &families, const QByteArray &folders = {}, const QByteArray &settings = {})
{
    // Not FcInitLoadConfig(), which takes several ms longer.
    FcConfig *config = FcConfigCreate();
    if (!config)
        return nullptr;
    QByteArray xml = "<fontconfig>";
    if (settings.isEmpty()) {
        FcConfigParseAndLoad(config, nullptr, 0);
    } else {
        // Without these, it would read each font file.
        xml += "<cachedir>/var/cache/fontconfig</cachedir><cachedir prefix=\"xdg\">fontconfig</cachedir>";
        for (const QByteArray &file : settings.split('\n'))
            xml += "<include ignore_missing=\"yes\">" + escaped(file) + "</include>";
    }
    if (!folders.isEmpty()) {
        xml += "<reset-dirs/>";
        for (const QByteArray &folder : folders.split('\n'))
            xml += "<dir>" + escaped(folder) + "</dir>";
    }
    xml += "<selectfont><acceptfont>";
    for (const QByteArray &family : families) {
        xml += "<pattern><patelt name=\"family\"><string>" + escaped(family) + "</string></patelt></pattern>";
    }
    // What is not accepted above. An empty pattern fits every font.
    xml += "</acceptfont><rejectfont><pattern></pattern></rejectfont></selectfont></fontconfig>";
    if (!FcConfigParseAndLoadFromMemory(config, bytes(xml), 0) || !FcConfigBuildFonts(config)) {
        FcConfigDestroy(config);
        return nullptr;
    }
    return config;
}

bool isEnough(FcConfig *config)
{
    const FcFontSet *set = FcConfigGetFonts(config, SystemFonts);
    if (!set)
        return false;
    for (const char32_t character : OwnCharacters) {
        bool found = !character; // the end
        for (int i = 0; i < set->count && !found; ++i)
            found = hasCharacter(set->fonts[i], character);
        if (!found)
            return false;
    }
    return true;
}

QByteArray foldersOf(FcConfig *config)
{
    QList<QByteArray> folders;
    const FcFontSet *set = FcConfigGetFonts(config, SystemFonts);
    for (int i = 0; i < set->count; ++i) {
        const QByteArray file = text(set->fonts[i], "file");
        const QByteArray folder = file.left(file.lastIndexOf('/'));
        if (folder.contains('\n'))
            return {}; // we could not store it
        if (!folders.contains(folder))
            folders.append(folder);
    }
    return folders.join('\n');
}

// The families that Qt would take for these characters if it knew all fonts.
QList<QByteArray> findFamilies(const QByteArray &interface, QSet<char32_t> missing)
{
    QList<QByteArray> families;
    FcConfig *all = FcInitLoadConfig();
    if (!all || !FcConfigBuildFonts(all))
        return families;
    FcPattern *pattern = FcPatternCreate();
    FcPatternAddString(pattern, "family", bytes(interface));
    FcPatternAddBool(pattern, "scalable", 1);
    FcConfigSubstitute(all, pattern, MatchPattern);
    FcDefaultSubstitute(pattern);
    int result = 0;
    if (FcFontSet *sorted = FcFontSort(all, pattern, 1, nullptr, &result)) {
        for (int i = 0; i < sorted->count && !missing.isEmpty(); ++i) {
            const FcPattern *font = sorted->fonts[i];
            if (!missing.removeIf([font](char32_t character) { return hasCharacter(font, character); }))
                continue;
            const QByteArray family = text(font, "family");
            if (!families.contains(family))
                families.append(family);
        }
        FcFontSetDestroy(sorted);
    }
    FcPatternDestroy(pattern);
    FcConfigDestroy(all);
    return families;
}

void search();

void finish()
{
    s_searching = false;
    // Meanwhile, other texts may have asked for more.
    search();
    if (s_searching)
        return;
    for (const auto &action : std::exchange(s_waiting, {}))
        action();
}

// Qt reads the list of fonts only once. Removing a font of our own is the public way to make it read it again.
void makeQtReadAgain(FcConfig *config)
{
    const FcFontSet *set = FcConfigGetFonts(config, SystemFonts);
    const QByteArray file = set && set->count ? text(set->fonts[0], "file") : QByteArray();
    QFontDatabase::addApplicationFont(QString::fromUtf8(file));
    FcConfigSetCurrent(config);
    QFontDatabase::removeAllApplicationFonts();
    // The search field keeps what it has found for its text until its font changes.
    for (QWidget *widget : QApplication::allWidgets()) {
        QEvent event(QEvent::FontChange);
        QCoreApplication::sendEvent(widget, &event);
        widget->update();
    }
}

void search()
{
    if (!s_allowed || s_searching || s_missing.isEmpty())
        return;
    s_searching = true;
    std::thread([interface = s_interface, families = s_families, missing = std::exchange(s_missing, {})]() mutable {
        QElapsedTimer timer;
        timer.start();
        const QList<QByteArray> found = findFamilies(interface, missing);
        families += found;
        FcConfig *config = found.isEmpty() ? nullptr : configFor(QList<QByteArray>{interface} + families);
        const double time = double(timer.nsecsElapsed()) / 1e6;
        QMetaObject::invokeMethod(qApp, [=, count = missing.size()] {
            QElapsedTimer timer;
            timer.start();
            if (config) {
                s_families = families;
                makeQtReadAgain(config);
            }
            if (isVerbose())
                say(QStringLiteral("fonts for %1 more characters: %2. Took %3 ms in the background and %4 ms here")
                        .arg(count)
                        .arg(found.isEmpty() ? QStringLiteral("none") : QString::fromUtf8(found.join(", ")))
                        .arg(time, 0, 'f', 1)
                        .arg(double(timer.nsecsElapsed()) / 1e6, 0, 'f', 1));
            finish();
        }, Qt::QueuedConnection);
    }).detach();
}

} // namespace

void loadInterfaceFont(const QByteArray &family, const QByteArray &folders, const QByteArray &settings)
{
    s_interface = family;
    if (!folders.isEmpty()) {
        FcConfig *config = configFor({family}, folders, settings);
        if (config && isEnough(config)) {
            FcConfigSetCurrent(config);
            return;
        }
    }
    FcConfig *config = configFor({family});
    if (config && isEnough(config)) {
        s_newFolders = foldersOf(config);
        FcConfigSetCurrent(config);
        return;
    }
    // Not installed, or only another name for a font. Qt then sees all of them and takes the best one.
    s_hasAll = true;
    FcInit();
}

void allowMoreFonts()
{
    s_allowed = true;
    if (!s_newFolders.isEmpty())
        rs_on_font_folders(toUtf8(s_newFolders));
    search();
}

void needFonts(const QString &text)
{
    if (s_hasAll)
        return;
    for (const char32_t character : text.toUcs4()) {
        if (character < 0x80 || s_seen.contains(character))
            continue;
        s_seen.insert(character);
        const QChar::Category category = QChar::category(character);
        // Nobody sees these, such as the joiner between two emojis.
        if (category == QChar::Other_Control || category == QChar::Other_Format || QChar::isSpace(character)
            || (character >= 0xfe00 && character <= 0xfe0f))
            continue;
        if (!QFontMetrics(QApplication::font()).inFontUcs4(character))
            s_missing.insert(character);
    }
    search();
}

void whenFontsAreReady(std::function<void()> action)
{
    if (s_searching || !s_missing.isEmpty())
        s_waiting.push_back(std::move(action));
    else
        action();
}
