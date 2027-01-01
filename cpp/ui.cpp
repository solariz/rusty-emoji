#include "ffi.h"
#include "fonts.h"
#include "grid.h"
#include "mover.h"
#include "paint.h"
#include "settings.h"
#include "widgets.h"

#include <QApplication>
#include <QElapsedTimer>
#include <QKeyEvent>
#include <QPainter>
#include <QTimer>
#include <QToolTip>
#include <QWindow>

#include <cstdlib>
#include <thread>
#include <utility>

#ifdef RUSTY_EMOJI_BENCH
#include <cstdio>
#endif

namespace {

constexpr int WindowWidth = 460;
constexpr int ShadowMargin = 8;
constexpr int BoxRadius = 12;
constexpr int Inset = ShadowMargin + 10;
constexpr int Spacing = 6;
constexpr int GridRows = 8;

constexpr int InnerWidth = WindowWidth - 2 * Inset;
constexpr int TabsTop = Inset + SearchField::Height + Spacing;
constexpr int LineTop = TabsTop + TabRow::Height + Spacing;
constexpr int GridTop = LineTop + 1 + Spacing;
constexpr QRect GridPlace(Inset, GridTop, InnerWidth, Grid::heightFor(GridRows));
constexpr int WindowHeight = GridTop + Grid::heightFor(GridRows) + Inset;

class PickerWindow : public QWidget
{
public:
    explicit PickerWindow(const UiInit &init)
        : m_mover(this, ShadowMargin)
        , m_search(this)
        , m_gear(this)
        , m_tabs(this)
        , m_grid(this)
        , m_settings(this)
        , m_bubble(this)
    {
        setWindowFlags(Qt::FramelessWindowHint);
        setAttribute(Qt::WA_TranslucentBackground);
        setFixedSize(WindowWidth, WindowHeight);

        constexpr int gearLeft = WindowWidth - Inset - GearButton::Size;
        m_search.setGeometry(Inset, Inset, gearLeft - Spacing - Inset, SearchField::Height);
        m_gear.setGeometry(gearLeft, Inset, GearButton::Size, GearButton::Size);
        m_tabs.setGeometry(Inset, TabsTop, InnerWidth, TabRow::Height);
        m_grid.setGeometry(GridPlace);
        m_settings.setGeometry(GridPlace);

        m_search.installEventFilter(this);
        m_grid.installEventFilter(this);
        m_settings.installEventFilter(this);
        // Comes before textChanged, and only if the user has typed.
        connect(&m_search, &QLineEdit::textEdited, this, [this] { m_typed = true; });
        connect(&m_search, &QLineEdit::textChanged, this, [this](const QString &text) {
            needFonts(text);
            rs_on_search(toUtf8(text.toUtf8()), std::exchange(m_typed, false));
        });
        m_search.setFocus();
        refreshTexts();
        m_grid.refresh();

        m_mover.place(toQString(init.screen), QPoint(init.x, init.y));
        connect(windowHandle(), &QWindow::screenChanged, this, [this] {
            if (m_painted)
                m_mover.report();
        });
    }

    void refresh()
    {
        m_grid.refresh();
        refreshRest();
    }

    void showCells()
    {
        m_grid.showFromTop();
        refreshRest();
        announceContent();
    }

    void focusCell(int cell)
    {
        m_grid.focusCell(cell);
        refreshRest();
    }

    void focusSearch()
    {
        // First, or the grid would announce a cell that is about to lose the focus.
        m_search.setFocus();
        refresh();
    }

    void clearSearch() { m_search.clear(); }

protected:
    void paintEvent(QPaintEvent *) override
    {
        QPainter painter(this);
        const qreal scale = devicePixelRatio();
        if (m_shadow.isNull() || m_shadowScale != scale)
            m_shadow = makeShadow(size(), ShadowMargin, BoxRadius, scale);
        m_shadowScale = scale;
        paintShadow(painter, m_shadow, size(), scale);
        painter.setRenderHint(QPainter::Antialiasing);
        painter.setPen(BorderColor);
        painter.setBrush(BoxColor);
        constexpr qreal edge = ShadowMargin + 0.5;
        painter.drawRoundedRect(QRectF(rect()).adjusted(edge, edge, -edge, -edge), BoxRadius, BoxRadius);
        painter.fillRect(Inset, LineTop, InnerWidth, 1, BorderColor);

        if (!m_painted) {
            m_painted = true;
            // Queued, so that the frame reaches the compositor first.
            QMetaObject::invokeMethod(this, [this] {
                rs_after_first_frame();
                m_mover.report();
                m_frameSent = true;
                becomeReady();
                // Normally the focus comes first.
                QTimer::singleShot(200, this, [this] { workInBackground(); });
            }, Qt::QueuedConnection);
            if (isVerbose())
                say(QStringLiteral("first paint, scale %1").arg(devicePixelRatio()));
        }
        m_mover.painted();
    }

    // All keys go through here before the search field or the grid sees them.
    bool eventFilter(QObject *object, QEvent *event) override
    {
        // A drag that started over an empty part of the grid or the settings.
        if (m_mover.isDragging() && event->type() == QEvent::MouseMove) {
            mouseMoveEvent(static_cast<QMouseEvent *>(event));
            return true;
        }
        if (m_mover.isDragging() && event->type() == QEvent::MouseButtonRelease) {
            mouseReleaseEvent(static_cast<QMouseEvent *>(event));
            return true;
        }
        if (event->type() == QEvent::KeyPress)
            return handleKey(*static_cast<QKeyEvent *>(event), object == &m_grid, object == &m_settings);
        // What an input method shows before the text is complete.
        if (event->type() == QEvent::InputMethod)
            needFonts(static_cast<QInputMethodEvent *>(event)->preeditString());
        if (event->type() == QEvent::KeyRelease) {
            const auto *key = static_cast<QKeyEvent *>(event);
            if (key->key() == Qt::Key_Shift && !key->isAutoRepeat())
                rs_on_shift_released();
        }
        return false;
    }

    void mousePressEvent(QMouseEvent *event) override
    {
        if (event->button() == Qt::LeftButton)
            m_mover.press(event->scenePosition());
    }

    void mouseMoveEvent(QMouseEvent *event) override { m_mover.move(event->scenePosition()); }

    void mouseReleaseEvent(QMouseEvent *event) override
    {
        if (event->button() == Qt::LeftButton && m_mover.isDragging())
            m_mover.release(event->scenePosition());
    }

    void changeEvent(QEvent *event) override
    {
        QWidget::changeEvent(event);
        if (event->type() != QEvent::ActivationChange)
            return;
        // The window starts inactive, which must not count as losing the focus.
        if (isActiveWindow()) {
            if (!m_wasActive && isVerbose())
                say(QStringLiteral("has the focus"));
            m_wasActive = true;
            // Queued, so that the search field shows its cursor first.
            QTimer::singleShot(0, this, [this] { becomeReady(); });
        } else if (m_wasActive && !m_mover.isDragging()) {
            rs_on_focus_lost();
        }
    }

private:
    // Moving the focus is decided here, everything else in Rust. Returns whether the key was used.
    bool handleKey(QKeyEvent &event, bool inGrid, bool inSettings)
    {
        const int key = event.key();
        const Qt::KeyboardModifiers modifiers = event.modifiers() & ~Qt::KeypadModifier;

        if (key == Qt::Key_F && modifiers == Qt::ControlModifier) {
            m_search.setFocus();
            return true;
        }
        if (key == Qt::Key_Comma && modifiers == Qt::ControlModifier) {
            rs_on_click(GroupGear, 0, 0, 0);
            return true;
        }
        if (key == Qt::Key_Tab || key == Qt::Key_Backtab) {
            if (inGrid || inSettings)
                m_search.setFocus();
            else
                focusContent();
            return true;
        }
        // In a text, left and right move the cursor.
        const bool isSideways = key == Qt::Key_Left || key == Qt::Key_Right;
        if (!inGrid && !inSettings && !(modifiers & ~Qt::ShiftModifier)
            && (key == Qt::Key_Down || (isSideways && m_search.text().isEmpty()))) {
            focusContent();
            return true;
        }
        if (inGrid && !(modifiers & ~Qt::ShiftModifier)) {
            switch (key) {
            case Qt::Key_Left:
                m_grid.moveFocus(-1, 0);
                return true;
            case Qt::Key_Right:
                m_grid.moveFocus(1, 0);
                return true;
            case Qt::Key_Up:
                if (!m_grid.moveFocus(0, -1))
                    m_search.setFocus();
                return true;
            case Qt::Key_Down:
                m_grid.moveFocus(0, 1);
                return true;
            case Qt::Key_PageUp:
                m_grid.movePage(-1);
                return true;
            case Qt::Key_PageDown:
                m_grid.movePage(1);
                return true;
            case Qt::Key_Home:
                m_grid.moveToEnd(false);
                return true;
            case Qt::Key_End:
                m_grid.moveToEnd(true);
                return true;
            }
        }
        if (inSettings && !(modifiers & ~Qt::ShiftModifier) && m_settings.handleKey(key, event.isAutoRepeat()))
            return true;
        // Whoever types wants to search, wherever the focus is. Only Space picks.
        if ((inGrid || inSettings) && isTyping(event)) {
            m_search.setFocus();
            QCoreApplication::sendEvent(&m_search, &event);
            return true;
        }
        // Holding a key down must not pick, add or remove again and again.
        const bool isEnter = key == Qt::Key_Return || key == Qt::Key_Enter;
        const bool once = isEnter || key == Qt::Key_Space || key == Qt::Key_D || key == Qt::Key_Delete;
        if (event.isAutoRepeat() && (isEnter || (inGrid && once)))
            return true;

        const int cell = inGrid ? m_grid.focusedCell() : -1;
        return rs_on_key(uint32_t(key), uint32_t(modifiers.toInt()), cell) || inGrid || inSettings;
    }

    bool isTyping(const QKeyEvent &event) const
    {
        if (event.modifiers() & (Qt::ControlModifier | Qt::AltModifier | Qt::MetaModifier))
            return false;
        const int key = event.key();
        if (key == Qt::Key_Backspace)
            return !m_search.text().isEmpty();
        // A dead key has no text yet.
        const bool isDead = key >= Qt::Key_Dead_Grave && key <= Qt::Key_Dead_Longsolidusoverlay;
        return isDead || (key != Qt::Key_Space && !event.text().isEmpty() && event.text().at(0).isPrint());
    }

    // From the search field to what is below it.
    void focusContent()
    {
        if (!m_settings.isHidden())
            m_settings.takeFocus();
        else if (rs_count(GroupGrid))
            m_grid.setFocus();
    }

    void refreshRest()
    {
        const bool settingsOpen = rs_view().settings_open;
        // The focus must not stay on something that disappears, or on a grid that got empty.
        if ((settingsOpen && m_grid.hasFocus()) || (!settingsOpen && m_settings.hasFocus())
            || (m_grid.hasFocus() && !rs_count(GroupGrid)))
            m_search.setFocus();
        m_grid.setVisible(!settingsOpen);
        const bool opens = settingsOpen && m_settings.isHidden();
        if (opens)
            m_settings.open();
        m_settings.setVisible(settingsOpen);
        if (opens)
            m_settings.takeFocus();
        m_settings.refresh();
        m_tabs.refresh();
        if (m_isComplete)
            warmUp();
        m_gear.update();
        m_search.update();
        refreshTexts();
        if (m_accent != accentColor()) {
            m_accent = accentColor();
            QPalette colors = m_search.palette();
            colors.setColor(QPalette::Highlight, m_accent);
            colors.setColor(QPalette::HighlightedText, textOn(m_accent));
            m_search.setPalette(colors);
        }
        m_bubble.refresh(GridPlace);
        m_grid.setCovered(m_bubble.isVisible());
    }

    // The window is complete and takes keys. Whatever comes now is work in the background.
    void becomeReady()
    {
        if (m_isReady || !m_frameSent || !m_wasActive)
            return;
        m_isReady = true;
        if (isVerbose())
            say(QStringLiteral("+++ App ready to use +++"));
        workInBackground();
    }

    // Kaomoji, and whatever else waits until the window takes keys.
    void workInBackground()
    {
        if (m_isComplete)
            return;
        m_isComplete = true;
        rs_on_ready();
        allowMoreFonts();
        m_grid.needKaomojiFonts();
        warmUp();
        whenFontsAreReady([this] { m_grid.showKaomoji(); });
    }

    // They need many fonts. Loading them only when their tab opens would stall it, so we do it in small
    // steps whenever there is nothing else to do. Does nothing if kaomoji are turned off.
    void warmUp()
    {
        if (m_isWarming || !rs_is_kaomoji(GroupTabs, rs_count(GroupTabs) - 1))
            return;
        m_isWarming = true;
        if (isVerbose())
            say(QStringLiteral("Preloading tab contents..."));
        constexpr int Limit = 100; // own lists can be long
        for (int i = 0; i < Limit; ++i) {
            const QString text = toQString(rs_kaomoji(uint32_t(i)));
            if (text.isEmpty())
                break;
            needFonts(text);
        }
        connect(&m_warmUp, &QTimer::timeout, this, [this] {
            QElapsedTimer timer;
            timer.start();
            if (m_warmed < Limit && m_grid.warmUp(m_warmed)) {
                ++m_warmed;
                m_slowest = qMax(m_slowest, timer.nsecsElapsed());
                return;
            }
            m_warmUp.stop();
            if (isVerbose())
                say(QStringLiteral("Preloading done: fonts for %1 kaomoji, slowest step %2 ms")
                        .arg(m_warmed)
                        .arg(double(m_slowest) / 1e6, 0, 'f', 2));
        });
        whenFontsAreReady([this] { m_warmUp.start(0); });
    }

    // They change with the language.
    void refreshTexts()
    {
        const QString search = toQString(rs_text(TextSearch));
        if (search != m_search.placeholderText()) {
            m_search.setPlaceholderText(search);
            m_search.setAccessibleName(search);
        }
    }

    // A screen reader cannot see which tab is open, or what Enter picks during a search.
    void announceContent()
    {
        const UiView view = rs_view();
        if (view.enter_target) {
            if (isAnnouncing())
                announce(&m_grid, toQString(rs_tooltip(GroupGrid, 0)));
        } else if (view.active_tab != m_tab && view.active_tab >= 0) {
            const QString name = toQString(rs_tooltip(GroupTabs, uint32_t(view.active_tab)));
            m_grid.setAccessibleName(name);
            announce(&m_tabs, name);
        }
        m_tab = view.active_tab;
    }

    Mover m_mover;
    SearchField m_search;
    GearButton m_gear;
    TabRow m_tabs;
    Grid m_grid;
    SettingsPanel m_settings;
    MessageBubble m_bubble; // the last one is on top
    QImage m_shadow;
    qreal m_shadowScale = 0;
    QColor m_accent = accentColor();
    int m_tab = -1;
    bool m_typed = false;
    QTimer m_warmUp;
    bool m_frameSent = false;
    bool m_isReady = false;
    bool m_isComplete = false;
    bool m_isWarming = false;
    int m_warmed = 0; // this many kaomoji have their fonts
    qint64 m_slowest = 0; // in ns
    bool m_painted = false;
    bool m_wasActive = false;
};

PickerWindow *s_window = nullptr;

QPalette darkPalette(const QColor &accent)
{
    QPalette palette(BoxColor);
    palette.setColor(QPalette::Text, TextColor);
    palette.setColor(QPalette::WindowText, TextColor);
    palette.setColor(QPalette::PlaceholderText, MutedColor);
    palette.setColor(QPalette::Highlight, accent);
    palette.setColor(QPalette::HighlightedText, textOn(accent));
    palette.setColor(QPalette::ToolTipBase, FieldColor);
    palette.setColor(QPalette::ToolTipText, TextColor);
    return palette;
}

#ifdef RUSTY_EMOJI_BENCH
// Prints how long we work on each input event, and on the paint that follows. The time in between,
// while Qt waits for the screen, is not ours and does not count.
class Application : public QApplication
{
public:
    using QApplication::QApplication;

    bool notify(QObject *object, QEvent *event) override
    {
        const char *name = nameOf(event->type());
        const bool isPaint = event->type() == QEvent::UpdateRequest;
        if (m_busy || (!name && !isPaint))
            return QApplication::notify(object, event);
        m_busy = true;
        QElapsedTimer timer;
        timer.start();
        const bool result = QApplication::notify(object, event);
        const double time = double(timer.nsecsElapsed()) / 1e6;
        m_busy = false;
        if (name) {
            m_name = name;
            m_handling += time;
        } else if (m_name) {
            std::printf("bench %s %.3f ms: event %.3f, paint %.3f\n", m_name, m_handling + time, m_handling, time);
            std::fflush(stdout);
            m_name = nullptr;
            m_handling = 0;
        }
        return result;
    }

private:
    static const char *nameOf(QEvent::Type type)
    {
        switch (type) {
        case QEvent::KeyPress:
            return "key";
        case QEvent::MouseButtonRelease:
            return "click";
        case QEvent::Wheel:
            return "scroll";
        default:
            return nullptr;
        }
    }

    bool m_busy = false;
    const char *m_name = nullptr;
    double m_handling = 0;
};
#else
using Application = QApplication;
#endif

} // namespace

int32_t ui_run(const UiInit *init)
{
    // We support nothing but Wayland, so a QT_QPA_PLATFORM from the user's environment must not win.
    static char name[] = "rusty-emoji";
    static char option[] = "-platform";
    static char platform[] = "wayland";
    static char *argv[] = {name, option, platform, nullptr};
    static int argc = 3;

    setVerbose(init->verbose);
    static QtMessageHandler defaultHandler = nullptr;
    defaultHandler = qInstallMessageHandler([](QtMsgType type, const QMessageLogContext &context, const QString &text) {
        // Some kaomoji have characters that the interface font lacks. Qt then takes another font, so this
        // is no problem, but it sounds like one.
        if (text.startsWith(u"OpenType support missing for"))
            return;
        if (isVerbose())
            say(u"Qt: " + text, type != QtDebugMsg && type != QtInfoMsg);
        else if (defaultHandler)
            defaultHandler(type, context, text);
    });

    // Keeps KDE's theme plugin and its libraries out, which would nearly triple the launch time.
    QApplication::setDesktopSettingsAware(false);
    QApplication::setStyle(QStringLiteral("Fusion"));
    hideDBus();
    // Takes several ms and would otherwise follow Qt's own start.
    std::thread fonts([family = toQString(init->font).toUtf8(), folders = toQString(init->font_folders).toUtf8(),
                       settings = toQString(init->font_settings).toUtf8()] {
        loadInterfaceFont(family, folders, settings);
    });
    // Never destroyed: Qt ends its threads then, and hangs if the compositor sends something at that moment.
    // The emoji would be lost and the program would stay. See ui_exit().
    new Application(argc, argv);
    fonts.join();

    const QPalette palette = darkPalette(accentColor());
    QFont font(toQString(init->font));
    QApplication::setFont(font);
    font.setPixelSize(12);
    QToolTip::setFont(font);
    QApplication::setPalette(palette);
    QToolTip::setPalette(palette);

    if (isVerbose()) {
        say(QStringLiteral("Qt %1").arg(QLatin1StringView(qVersion())));
        for (const QScreen *screen : QGuiApplication::screens()) {
            const QRect place = screen->geometry();
            say(QStringLiteral("screen %1: %2x%3 at %4, %5")
                    .arg(screen->name())
                    .arg(place.width())
                    .arg(place.height())
                    .arg(place.x())
                    .arg(place.y()));
        }
    }

    int32_t result = 0;
    {
        PickerWindow window(*init);
        s_window = &window;
        window.show();
        result = QApplication::exec();
        s_window = nullptr;
    }
    // The compositor must know that the window is gone, or it would send us the keys that insert the emoji.
    QGuiApplication::sync();
    return result;
}

void ui_exit(int32_t code)
{
    std::_Exit(code);
}

void ui_close()
{
    if (s_window)
        s_window->close();
}

void ui_wake()
{
    if (QCoreApplication *app = QCoreApplication::instance())
        QMetaObject::invokeMethod(app, [] { rs_on_wake(); }, Qt::QueuedConnection);
}

void ui_refresh()
{
    if (s_window)
        s_window->refresh();
}

void ui_show_cells()
{
    if (s_window)
        s_window->showCells();
}

void ui_focus_cell(uint32_t cell)
{
    if (s_window)
        s_window->focusCell(int(cell));
}

void ui_focus_search()
{
    if (s_window)
        s_window->focusSearch();
}

void ui_clear_search()
{
    if (s_window)
        s_window->clearSearch();
}
