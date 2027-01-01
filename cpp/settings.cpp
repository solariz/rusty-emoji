#include "settings.h"

#include "paint.h"

#include <QDesktopServices>
#include <QMouseEvent>
#include <QPainter>
#include <QUrl>

#include <algorithm>

namespace {

constexpr int PagesHeight = 30;
constexpr int PagesGap = 5;
constexpr int RowHeight = 35;
constexpr int Padding = 12;
constexpr int BoxSize = 18;
constexpr int ArrowSize = 22;
constexpr int ChoiceWidth = 138;
constexpr int KeyHeight = 18;
constexpr uint32_t PageTitles[] = {TextPageSettings, TextPageHelp, TextPageAbout};

struct RowTexts {
    QString label;
    QString hint;
    QString value;
};

RowTexts rowTexts(int row)
{
    RowTexts texts;
    rs_option_texts(uint32_t(row), &texts, [](void *target, Utf8 label, Utf8 hint, Utf8 value) {
        *static_cast<RowTexts *>(target) = {toQString(label), toQString(hint), toQString(value)};
    });
    return texts;
}

QFont sized(QFont font, int pixels)
{
    font.setPixelSize(pixels);
    return font;
}

// Every text of a list.
QStringList listTexts(uint32_t list)
{
    QStringList texts;
    for (QString text; !(text = toQString(rs_list(list, uint32_t(texts.size())))).isEmpty();)
        texts << text;
    return texts;
}

QString linkText()
{
    return toQString(rs_text(TextRepository)).remove(QStringLiteral("https://"));
}

// Few fonts have arrows, and finding one of them takes long.
void paintArrow(QPainter &painter, const QPointF &center, int degrees)
{
    painter.save();
    painter.translate(center);
    painter.rotate(degrees);
    painter.setPen(QPen(TextColor, 1.3, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    painter.drawLine(QPointF(-4, 0), QPointF(4, 0));
    const QPointF tip[] = {QPointF(1, -3), QPointF(4, 0), QPointF(1, 3)};
    painter.drawPolyline(tip, 3);
    painter.restore();
}

void paintKeys(QPainter &painter, QPoint position, const QString &keys)
{
    for (const QString &key : keys.split(u' ')) {
        const int textWidth = painter.fontMetrics().horizontalAdvance(key);
        if (key == u"+") {
            painter.setPen(MutedColor);
            painter.drawText(QRect(position, QSize(textWidth, KeyHeight)), Qt::AlignCenter, key);
            position.rx() += textWidth + 3;
            continue;
        }
        const qsizetype arrow = QStringView(u"→↓←↑").indexOf(key);
        const QRect cap(position, QSize(arrow < 0 ? qMax(KeyHeight, textWidth + 10) : KeyHeight, KeyHeight));
        painter.setPen(Qt::NoPen);
        painter.setBrush(QColor(0x5a, 0x5d, 0x66));
        painter.drawRoundedRect(cap, 4, 4);
        // The lower edge is thicker, like a real key.
        painter.setBrush(FieldColor);
        painter.drawRoundedRect(QRectF(cap).adjusted(1, 1, -1, -2.5), 3, 3);
        if (arrow < 0) {
            painter.setPen(TextColor);
            painter.drawText(cap.adjusted(0, 0, 0, -1), Qt::AlignCenter, key);
        } else {
            paintArrow(painter, QRectF(cap).center() - QPointF(0, 0.7), int(arrow) * 90);
        }
        position.rx() += cap.width() + 3;
    }
}

} // namespace

SettingsPanel::SettingsPanel(QWidget *parent)
    : QWidget(parent)
    , m_tones(this)
    , m_genders(this)
{
    setAttribute(Qt::WA_OpaquePaintEvent);
    setMouseTracking(true);
    hide();
}

void SettingsPanel::open()
{
    m_row = 0;
    setPage(Options);
}

void SettingsPanel::takeFocus()
{
    setFocus();
    announceFocus();
}

void SettingsPanel::refresh()
{
    m_tones.update();
    m_genders.update();
    update();
}

void SettingsPanel::setPage(int page)
{
    m_page = page;
    if (page != Options)
        m_row = PagesRow;
    m_tones.setVisible(page == Options);
    m_genders.setVisible(page == Options);
    update();
}

bool SettingsPanel::handleKey(int key, bool isRepeated)
{
    const int step = key == Qt::Key_Left ? -1 : 1;
    const bool isUsed = key == Qt::Key_Left || key == Qt::Key_Right || key == Qt::Key_Space
        || key == Qt::Key_Return || key == Qt::Key_Enter;
    // Holding a key down must not turn something on and off again and again.
    if (isRepeated && isUsed)
        return true;
    switch (key) {
    case Qt::Key_Up:
        m_row = qMax(int(PagesRow), m_row - 1);
        break;
    case Qt::Key_Down:
        m_row = qMin(lastRow(), m_row + 1);
        break;
    case Qt::Key_Left:
    case Qt::Key_Right:
        if (m_row == PagesRow)
            setPage(qBound(0, m_page + step, PageCount - 1));
        else if (m_page == Options)
            rs_on_option(uint32_t(m_row), step);
        break;
    case Qt::Key_Space:
    case Qt::Key_Return:
    case Qt::Key_Enter:
        if (m_row == PagesRow)
            setPage((m_page + 1) % PageCount);
        else if (m_page == About)
            openLink();
        else
            rs_on_option(uint32_t(m_row), 0);
        break;
    default:
        return false;
    }
    announceFocus();
    update();
    return true;
}

void SettingsPanel::announceFocus()
{
    if (m_row == PagesRow) {
        QStringList texts(toQString(rs_text(PageTitles[m_page])));
        if (m_page == Help) {
            texts += listTexts(ListSteps);
            const QStringList keys = listTexts(ListKeys);
            const QStringList names = listTexts(ListKeyNames);
            for (qsizetype i = 0; i < qMin(keys.size(), names.size()); ++i)
                texts << keys[i] + u": " + names[i];
        } else if (m_page == About) {
            texts += listTexts(ListAboutTexts);
        }
        announce(this, texts.join(u'\n'));
        return;
    }
    if (m_page == About) {
        announce(this, toQString(rs_text(TextRepository)));
        return;
    }
    const RowTexts texts = rowTexts(m_row);
    QString value = texts.value;
    const int kind = rs_option(uint32_t(m_row)).kind;
    if (kind == OptionTones)
        value = toQString(rs_tooltip(GroupTones, rs_view().tone));
    else if (kind == OptionGenders)
        value = toQString(rs_tooltip(GroupGenders, rs_view().gender));
    announce(this, texts.label + u": " + value + u". " + texts.hint);
}

QRect SettingsPanel::pageRect(int page) const
{
    const int half = width() / PageCount;
    return QRect(page * half, 0, half, PagesHeight);
}

QRect SettingsPanel::rowRect(int row) const
{
    return QRect(0, PagesHeight + PagesGap + row * RowHeight, width(), RowHeight);
}

QRect SettingsPanel::arrowRect(int row, bool right) const
{
    const QRect rect = rowRect(row);
    const int x = rect.right() + 1 - Padding - (right ? ArrowSize : ChoiceWidth);
    return QRect(x, rect.y() + (RowHeight - ArrowSize) / 2, ArrowSize, ArrowSize);
}

int SettingsPanel::lastRow() const
{
    if (m_page == Options)
        return int(rs_count(GroupOptions)) - 1;
    return m_page == About ? LinkRow : PagesRow;
}

QRect SettingsPanel::linkRect() const
{
    const int linkWidth = QFontMetrics(sized(font(), 12)).horizontalAdvance(linkText()) + 8;
    return QRect(width() - Padding - linkWidth + 4, PagesHeight + 10, linkWidth, 20);
}

void SettingsPanel::openLink()
{
    const QString address = toQString(rs_text(TextRepository));
    restoreDBus();
    if (!QDesktopServices::openUrl(QUrl(address)) && isVerbose())
        say(u"cannot open " + address, true);
}

int SettingsPanel::targetAt(const QPoint &position) const
{
    for (int page = 0; page < PageCount; ++page) {
        if (pageRect(page).contains(position))
            return pageTarget(page);
    }
    if (m_page == About && linkRect().contains(position))
        return LinkRow;
    const int rows = m_page == Options ? int(rs_count(GroupOptions)) : 0;
    for (int row = 0; row < rows; ++row) {
        if (rowRect(row).contains(position))
            return row;
    }
    return Nothing;
}

void SettingsPanel::resizeEvent(QResizeEvent *)
{
    const auto place = [this](QWidget &buttons, int kind, int buttonWidth, int buttonHeight) {
        for (int row = 0; row < int(rs_count(GroupOptions)); ++row) {
            if (rs_option(uint32_t(row)).kind == kind)
                buttons.setGeometry(width() - Padding - buttonWidth, rowRect(row).y() + (RowHeight - buttonHeight) / 2,
                                    buttonWidth, buttonHeight);
        }
    };
    place(m_tones, OptionTones, ToneRow::Width, ToneRow::Size);
    place(m_genders, OptionGenders, GenderRow::Width, GenderRow::Size);
}

void SettingsPanel::paintEvent(QPaintEvent *)
{
    QPainter painter(this);
    painter.fillRect(rect(), BoxColor);
    painter.setRenderHint(QPainter::Antialiasing);
    paintPages(painter);
    if (m_page == Help)
        paintHelp(painter);
    else if (m_page == About)
        paintAbout(painter);
    if (m_page != Options)
        return;
    for (int row = 0; row < int(rs_count(GroupOptions)); ++row)
        paintRow(painter, row);
}

void SettingsPanel::paintPages(QPainter &painter)
{
    painter.setPen(Qt::NoPen);
    painter.setBrush(FieldColor);
    painter.drawRoundedRect(QRect(0, 0, width(), PagesHeight), 8, 8);
    painter.setFont(sized(font(), 13));
    for (int page = 0; page < PageCount; ++page) {
        const bool active = page == m_page;
        if (active || m_hovered == pageTarget(page)) {
            const bool focused = active && hasFocus() && m_row == PagesRow;
            painter.setPen(focused ? QColor(255, 255, 255, 89) : QColor(Qt::transparent));
            painter.setBrush(active ? BorderColor : HoverColor);
            painter.drawRoundedRect(QRectF(pageRect(page)).adjusted(2.5, 2.5, -2.5, -2.5), 6, 6);
        }
        painter.setPen(active ? TextColor : MutedColor);
        painter.drawText(pageRect(page), Qt::AlignCenter, toQString(rs_text(PageTitles[page])));
    }
}

void SettingsPanel::paintRow(QPainter &painter, int row)
{
    const QRect rect = rowRect(row);
    const UiOption option = rs_option(uint32_t(row));
    const RowTexts texts = rowTexts(row);
    const bool clickable = option.kind == OptionCheckbox || option.kind == OptionChoice;

    painter.save();
    if (clickable && m_hovered == row) {
        painter.setPen(Qt::NoPen);
        painter.setBrush(HoverColor);
        painter.drawRoundedRect(rect.adjusted(0, 1, 0, -1), 6, 6);
    }
    if (hasFocus() && m_row == row) {
        painter.setPen(QColor(255, 255, 255, 89));
        painter.setBrush(Qt::NoBrush);
        painter.drawRoundedRect(QRectF(rect).adjusted(0.5, 1.5, -0.5, -1.5), 6, 6);
    }

    const QRect text = rect.adjusted(Padding, 1, -Padding, -3);
    painter.setFont(sized(font(), 13));
    painter.setPen(TextColor);
    painter.drawText(text, (texts.hint.isEmpty() ? Qt::AlignVCenter : Qt::AlignTop) | Qt::AlignLeft, texts.label);
    painter.setFont(sized(font(), 11));
    painter.setPen(MutedColor);
    painter.drawText(text, Qt::AlignBottom | Qt::AlignLeft, texts.hint);

    if (option.kind == OptionCheckbox) {
        const QColor accent = accentColor();
        const QRectF box(rect.right() + 1 - Padding - BoxSize, rect.y() + (RowHeight - BoxSize) / 2, BoxSize, BoxSize);
        painter.setPen(QPen(option.checked ? accent : MutedColor, 1.5));
        painter.setBrush(option.checked ? accent : FieldColor);
        painter.drawRoundedRect(box.adjusted(0.75, 0.75, -0.75, -0.75), 4, 4);
        if (option.checked) {
            painter.setPen(QPen(textOn(accent), 2, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
            const QPointF check[] = {box.topLeft() + QPointF(4.8, 9.3), box.topLeft() + QPointF(7.8, 12.3),
                                     box.topLeft() + QPointF(13.2, 6.2)};
            painter.drawPolyline(check, 3);
        }
    } else if (option.kind == OptionChoice) {
        const QRect left = arrowRect(row, false);
        const QRect right = arrowRect(row, true);
        painter.setFont(sized(font(), 13));
        painter.setPen(TextColor);
        painter.drawText(QRect(left.topRight(), right.bottomLeft()), Qt::AlignCenter, texts.value);
        painter.setPen(QPen(m_hovered == row ? TextColor : MutedColor, 1.8, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        for (const int side : {-1, 1}) {
            const QPointF center = QRectF(side < 0 ? left : right).center();
            const QPointF arrow[] = {center + QPointF(-2 * side, -4.5), center + QPointF(2.5 * side, 0),
                                     center + QPointF(-2 * side, 4.5)};
            painter.drawPolyline(arrow, 3);
        }
    }
    painter.restore();
}

void SettingsPanel::paintHelp(QPainter &painter)
{
    constexpr int StepHeight = 22;
    constexpr int KeyRowHeight = 24;
    constexpr int HeaderHeight = 22;
    constexpr int NumberSize = 17;
    constexpr int KeysWidth = 99;

    int y = PagesHeight + 4;
    paintHeader(painter, font(), QRect(Padding, y, width() - 2 * Padding, HeaderHeight), toQString(rs_text(TextHelpSteps)));
    y += HeaderHeight;
    const QColor accent = accentColor();
    const QStringList steps = listTexts(ListSteps);
    for (qsizetype i = 0; i < steps.size(); ++i) {
        const QRect number(Padding, y + (StepHeight - NumberSize) / 2, NumberSize, NumberSize);
        painter.setPen(Qt::NoPen);
        painter.setBrush(accent);
        painter.drawEllipse(number);
        QFont bold = sized(font(), 11);
        bold.setBold(true);
        painter.setFont(bold);
        painter.setPen(textOn(accent));
        painter.drawText(number, Qt::AlignCenter, QString::number(i + 1));
        painter.setFont(sized(font(), 12));
        painter.setPen(TextColor);
        painter.drawText(QRect(number.right() + 10, y, width() - number.right() - 10, StepHeight), Qt::AlignVCenter, steps[i]);
        y += StepHeight;
    }

    y += 8;
    paintHeader(painter, font(), QRect(Padding, y, width() - 2 * Padding, HeaderHeight), toQString(rs_text(TextHelpKeys)));
    y += HeaderHeight + 2;
    const QStringList keys = listTexts(ListKeys);
    const QStringList names = listTexts(ListKeyNames);
    const int perColumn = int(keys.size() + 1) / 2;
    const int columnWidth = (width() - 2 * Padding) / 2 + 4;
    // With a wide interface font, the columns would touch.
    const QFontMetrics metrics(sized(font(), 12));
    const bool isWide = std::any_of(names.begin(), names.end(), [&](const QString &name) {
        return metrics.horizontalAdvance(name) > columnWidth - KeysWidth - 4;
    });
    for (int i = 0; i < int(qMin(keys.size(), names.size())); ++i) {
        const QPoint place(Padding + i / perColumn * columnWidth, y + i % perColumn * KeyRowHeight);
        painter.setFont(sized(font(), isWide ? 10 : 11));
        paintKeys(painter, place + QPoint(0, (KeyRowHeight - KeyHeight) / 2), keys[i]);
        painter.setFont(sized(font(), isWide ? 11 : 12));
        painter.setPen(TextColor);
        painter.drawText(QRect(place.x() + KeysWidth, place.y(), columnWidth - KeysWidth, KeyRowHeight), Qt::AlignVCenter, names[i]);
    }
}

void SettingsPanel::paintAbout(QPainter &painter)
{
    painter.setFont(sized(font(), 15));
    painter.setPen(TextColor);
    painter.drawText(QRect(Padding, PagesHeight + 10, width(), 20), Qt::AlignVCenter, toQString(rs_text(TextAboutTitle)));

    QFont linkFont = sized(font(), 12);
    linkFont.setUnderline(m_hovered == LinkRow);
    painter.setFont(linkFont);
    painter.setPen(accentColor());
    painter.drawText(linkRect(), Qt::AlignCenter, linkText());
    if (hasFocus() && m_row == LinkRow) {
        painter.setPen(QColor(255, 255, 255, 89));
        painter.setBrush(Qt::NoBrush);
        painter.drawRoundedRect(QRectF(linkRect()).adjusted(0.5, 0.5, -0.5, -0.5), 4, 4);
    }

    const QStringList titles = listTexts(ListAboutTitles);
    const QStringList texts = listTexts(ListAboutTexts);
    const auto paintText = [&](int y, int size, const QColor &color, const QString &text, bool measureOnly) {
        const QRect place(Padding, y, width() - 2 * Padding, height());
        constexpr int flags = Qt::AlignTop | Qt::TextWordWrap;
        painter.setFont(sized(font(), size));
        const QRect used = painter.boundingRect(place, flags, text);
        painter.setPen(color);
        if (!measureOnly)
            painter.drawText(place, flags, text);
        return used.bottom();
    };
    const auto paintSections = [&](int smaller, bool measureOnly) {
        int bottom = linkRect().bottom() + 3;
        for (qsizetype i = 0; i < qMin(titles.size(), texts.size()); ++i) {
            bottom = paintText(bottom + 9, 12 - smaller, TextColor, titles[i], measureOnly);
            bottom = paintText(bottom + 2, 11 - smaller, MutedColor, texts[i], measureOnly);
        }
        return bottom;
    };
    // With a wide interface font, the text would not fit.
    int smaller = 0;
    while (smaller < 3 && paintSections(smaller, true) >= height())
        ++smaller;
    paintSections(smaller, false);
}

void SettingsPanel::mousePressEvent(QMouseEvent *event)
{
    if (event->button() != Qt::LeftButton)
        return;
    m_pressed = targetAt(event->position().toPoint());
    if (m_pressed == Nothing) {
        event->ignore(); // the window can be moved from here
        return;
    }
    // The arrow keys go on from here.
    m_row = qMax(m_pressed, int(PagesRow));
    setFocus();
    update();
}

void SettingsPanel::mouseMoveEvent(QMouseEvent *event)
{
    setHovered(targetAt(event->position().toPoint()));
}

void SettingsPanel::mouseReleaseEvent(QMouseEvent *event)
{
    if (event->button() != Qt::LeftButton)
        return;
    const QPoint position = event->position().toPoint();
    const int target = targetAt(position);
    const bool clicked = target != Nothing && target == m_pressed;
    m_pressed = Nothing;
    if (!clicked)
        return;
    if (target < 0) {
        setPage(-2 - target);
        return;
    }
    if (m_page == About) {
        openLink();
        return;
    }
    const int kind = rs_option(uint32_t(target)).kind;
    if (kind == OptionCheckbox)
        rs_on_option(uint32_t(target), 1);
    else if (kind == OptionChoice)
        rs_on_option(uint32_t(target), position.x() < arrowRect(target, false).right() + ChoiceWidth / 4 ? -1 : 1);
}

void SettingsPanel::leaveEvent(QEvent *)
{
    setHovered(Nothing);
}

void SettingsPanel::setHovered(int target)
{
    if (target != m_hovered) {
        m_hovered = target;
        setCursor(m_page == About && target == LinkRow ? Qt::PointingHandCursor : Qt::ArrowCursor);
        update();
    }
}
