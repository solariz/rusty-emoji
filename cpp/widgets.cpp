#include "widgets.h"

#include "fonts.h"
#include "paint.h"

#include <QHelpEvent>
#include <QPainter>
#include <QPainterPath>
#include <QToolTip>

#include <cmath>

ClearButton::ClearButton(QWidget *parent)
    : QAbstractButton(parent)
{
    setFocusPolicy(Qt::NoFocus);
    setCursor(Qt::ArrowCursor);
}

void ClearButton::paintEvent(QPaintEvent *)
{
    QPainter painter(this);
    painter.setRenderHint(QPainter::Antialiasing);
    painter.setPen(QPen(underMouse() ? TextColor : MutedColor, 1.5, Qt::SolidLine, Qt::RoundCap));
    const QPointF center = QRectF(rect()).center();
    painter.drawLine(center + QPointF(-4, -4), center + QPointF(4, 4));
    painter.drawLine(center + QPointF(-4, 4), center + QPointF(4, -4));
}

SearchField::SearchField(QWidget *parent)
    : QLineEdit(parent)
    , m_clear(this)
{
    setFrame(false);
    setTextMargins(8, 0, Height - 4, 0);
    // A right-click would open Qt's menu, and with it a second window that takes the focus.
    setContextMenuPolicy(Qt::NoContextMenu);

    QFont textFont = font();
    textFont.setPixelSize(14);
    setFont(textFont);

    // The style would fill a plain rectangle over our rounded corners.
    QPalette colors = palette();
    colors.setColor(QPalette::Base, Qt::transparent);
    setPalette(colors);

    m_clear.hide();
    connect(&m_clear, &QAbstractButton::clicked, this, &QLineEdit::clear);
    connect(this, &QLineEdit::textChanged, &m_clear, [this](const QString &text) {
        m_clear.setVisible(!text.isEmpty());
    });
}

void SearchField::paintEvent(QPaintEvent *event)
{
    {
        QPainter painter(this);
        painter.setRenderHint(QPainter::Antialiasing);
        painter.setPen(hasFocus() ? accentColor() : BorderColor);
        painter.setBrush(FieldColor);
        painter.drawRoundedRect(QRectF(rect()).adjusted(0.5, 0.5, -0.5, -0.5), 8, 8);
    }
    QLineEdit::paintEvent(event);
}

void SearchField::resizeEvent(QResizeEvent *event)
{
    QLineEdit::resizeEvent(event);
    m_clear.setGeometry(width() - height(), 0, height(), height());
}

ButtonRow::ButtonRow(QWidget *parent, uint32_t group, QSize button, int gap)
    : QWidget(parent)
    , m_group(group)
    , m_size(button)
    , m_gap(gap)
{
    setMouseTracking(true);
    setAttribute(Qt::WA_OpaquePaintEvent);
}

bool ButtonRow::event(QEvent *event)
{
    if (event->type() != QEvent::ToolTip)
        return QWidget::event(event);
    const auto *help = static_cast<QHelpEvent *>(event);
    const int index = buttonAt(help->pos());
    if (index < 0)
        QToolTip::hideText();
    else
        QToolTip::showText(help->globalPos(), toQString(rs_tooltip(m_group, uint32_t(index))), this, buttonRect(index));
    return true;
}

void ButtonRow::paintEvent(QPaintEvent *event)
{
    QPainter painter(this);
    painter.fillRect(event->rect(), BoxColor);
    painter.setRenderHint(QPainter::Antialiasing);
    prepare();
    const int count = int(rs_count(m_group));
    for (int i = 0; i < count; ++i) {
        if (buttonRect(i).intersects(event->rect()))
            paintButton(painter, i, buttonRect(i), i == m_hovered);
    }
}

void ButtonRow::mousePressEvent(QMouseEvent *event)
{
    if (event->button() == Qt::LeftButton)
        m_pressed = buttonAt(event->position().toPoint());
}

void ButtonRow::mouseMoveEvent(QMouseEvent *event)
{
    setHovered(buttonAt(event->position().toPoint()));
}

void ButtonRow::mouseReleaseEvent(QMouseEvent *event)
{
    if (event->button() != Qt::LeftButton)
        return;
    const int index = buttonAt(event->position().toPoint());
    const bool clicked = index >= 0 && index == m_pressed;
    m_pressed = -1;
    if (clicked)
        rs_on_click(m_group, uint32_t(index), 0, event->modifiers().testFlag(Qt::ShiftModifier));
}

void ButtonRow::leaveEvent(QEvent *)
{
    setHovered(-1);
}

QRect ButtonRow::buttonRect(int index) const
{
    return QRect(QPoint(index * (m_size.width() + m_gap), 0), m_size);
}

int ButtonRow::buttonAt(const QPoint &position) const
{
    if (!rect().contains(position))
        return -1;
    const int index = position.x() / (m_size.width() + m_gap);
    return index < int(rs_count(m_group)) && buttonRect(index).contains(position) ? index : -1;
}

void ButtonRow::setHovered(int index)
{
    if (index != m_hovered) {
        m_hovered = index;
        update();
    }
}

static void drawStar(QPainter &painter, const QPointF &center)
{
    constexpr int Tips = 5;
    constexpr qreal Outer = 9.5;
    constexpr qreal Inner = 4.6;
    QPolygonF star;
    for (int i = 0; i < 2 * Tips; ++i) {
        const qreal angle = M_PI * i / Tips;
        const qreal radius = i % 2 ? Inner : Outer;
        star << center + QPointF(radius * std::sin(angle), 0.5 - radius * std::cos(angle));
    }
    painter.setBrush(Qt::NoBrush);
    painter.setPen(QPen(Qt::white, 1.6, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    painter.drawPolygon(star);
}

// The character ツ. Only large fonts have it, and loading one would delay the first frame.
static void drawTsu(QPainter &painter, const QPointF &center)
{
    painter.save();
    painter.translate(center);
    painter.setBrush(Qt::NoBrush);
    painter.setPen(QPen(TextColor, 1.7, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    painter.drawLine(QPointF(-6.2, -3.6), QPointF(-4.8, -0.2));
    painter.drawLine(QPointF(-1.4, -4.6), QPointF(-0.2, -1.2));
    QPainterPath sweep(QPointF(6, -4.2));
    sweep.cubicTo(QPointF(5.2, 1), QPointF(2, 4.6), QPointF(-3.6, 6.2));
    painter.drawPath(sweep);
    painter.restore();
}

TabRow::TabRow(QWidget *parent)
    : ButtonRow(parent, GroupTabs, QSize(Height, Height), 0)
{
}

void TabRow::refresh()
{
    setButtonSize(QSize(width() / int(rs_count(GroupTabs)), Height));
    update();
}

void TabRow::prepare()
{
    m_pixels = rs_prepare_images(GroupTabs, TabHome + 1, rs_count(GroupTabs) - 1, devicePixelRatio());
}

void TabRow::paintButton(QPainter &painter, int index, const QRect &rect, bool hovered)
{
    const bool active = rs_view().active_tab == index;
    if (active || hovered) {
        painter.setPen(Qt::NoPen);
        painter.setBrush(active ? QColor(255, 255, 255, 31) : HoverColor); // 12 %
        painter.drawRoundedRect(rect, 6, 6);
    }
    if (active)
        painter.fillRect(rect.x() + 7, rect.bottom() - 1, rect.width() - 14, 2, accentColor());
    if (index == int(TabHome)) {
        drawStar(painter, QRectF(rect).center());
        return;
    }
    if (rs_is_kaomoji(GroupTabs, uint32_t(index))) {
        drawTsu(painter, QRectF(rect).center());
        return;
    }
    QRect icon(0, 0, 24, 24);
    icon.moveCenter(rect.center());
    drawEmoji(painter, GroupTabs, uint32_t(index), icon, m_pixels);
}

ToneRow::ToneRow(QWidget *parent)
    : ButtonRow(parent, GroupTones, QSize(Size, Size), Gap)
{
}

void ToneRow::paintButton(QPainter &painter, int index, const QRect &rect, bool hovered)
{
    constexpr QRgb Colors[] = {0xfffbbf24, 0xfffddbb4, 0xffe8aa80, 0xffc68642, 0xff8b5a2b, 0xff4a2912};
    if (index >= int(std::size(Colors)))
        return;
    const bool active = rs_view().tone == uint32_t(index);
    QPen pen(Qt::NoPen);
    if (active)
        pen = QPen(TextColor, 2);
    else if (hovered)
        pen = QPen(MutedColor, 1);
    painter.setPen(pen);
    painter.setBrush(QColor(Colors[index]));
    const qreal inset = active || hovered ? pen.widthF() / 2 : 0;
    painter.drawEllipse(QRectF(rect).adjusted(inset, inset, -inset, -inset));
}

GenderRow::GenderRow(QWidget *parent)
    : ButtonRow(parent, GroupGenders, QSize(Size, Size), Gap)
{
}

// Painted by hand, because few fonts have these signs and they would not match each other.
void GenderRow::paintButton(QPainter &painter, int index, const QRect &rect, bool hovered)
{
    const bool active = rs_view().gender == uint32_t(index);
    painter.setPen(QPen(active ? accentColor() : hovered ? TextColor : MutedColor, 1.6, Qt::SolidLine, Qt::RoundCap));
    painter.setBrush(Qt::NoBrush);
    const QPointF center = QRectF(rect).center();
    switch (index) {
    case 0:
        painter.drawEllipse(center, 5, 5);
        break;
    case 1: {
        painter.drawEllipse(center + QPointF(-1.5, 1.5), 4.5, 4.5);
        const QPointF tip = center + QPointF(6, -6);
        painter.drawLine(center + QPointF(1.7, -1.7), tip);
        painter.drawLine(tip, tip + QPointF(-4, 0));
        painter.drawLine(tip, tip + QPointF(0, 4));
        break;
    }
    case 2:
        painter.drawEllipse(center + QPointF(0, -2.5), 4.5, 4.5);
        painter.drawLine(center + QPointF(0, 2), center + QPointF(0, 8));
        painter.drawLine(center + QPointF(-2.8, 5), center + QPointF(2.8, 5));
        break;
    }
}

GearButton::GearButton(QWidget *parent)
    : ButtonRow(parent, GroupGear, QSize(Size, Size), 0)
{
}

void GearButton::paintButton(QPainter &painter, int, const QRect &rect, bool hovered)
{
    const bool active = rs_view().settings_open;
    if (active || hovered) {
        painter.setPen(Qt::NoPen);
        painter.setBrush(active ? QColor(255, 255, 255, 31) : HoverColor);
        painter.drawRoundedRect(rect, 8, 8);
    }
    constexpr int Teeth = 8;
    const QColor color = active ? accentColor() : hovered ? TextColor : MutedColor;
    painter.save();
    painter.translate(QRectF(rect).center());
    painter.setBrush(Qt::NoBrush);
    painter.setPen(QPen(color, 2.2));
    painter.drawEllipse(QPointF(), 5.2, 5.2);
    painter.setPen(QPen(color, 3, Qt::SolidLine, Qt::FlatCap));
    for (int i = 0; i < Teeth; ++i) {
        painter.drawLine(QPointF(0, -5.8), QPointF(0, -8.6));
        painter.rotate(360.0 / Teeth);
    }
    painter.restore();
}

MessageBubble::MessageBubble(QWidget *parent)
    : QWidget(parent)
{
    setAttribute(Qt::WA_TransparentForMouseEvents);
    QFont textFont = font();
    textFont.setPixelSize(12);
    setFont(textFont);
    m_timer.setSingleShot(true);
    connect(&m_timer, &QTimer::timeout, this, [] { rs_on_message_seen(); });
    hide();
}

int MessageBubble::itemWidth(uint32_t index) const
{
    constexpr int gap = 3;
    if (!rs_is_kaomoji(GroupCollected, index))
        return EmojiSize + gap;
    const QString text = shortened(toQString(rs_image_text(GroupCollected, index)));
    needFonts(text);
    return fontMetrics().horizontalAdvance(text) + 2 * gap;
}

void MessageBubble::refresh(const QRect &area)
{
    const UiView view = rs_view();
    const uint32_t count = rs_count(GroupCollected);
    const QString text = toQString(rs_status());
    if (text != m_text)
        announce(this, text);
    m_text = text;
    setVisible(count || !m_text.isEmpty());
    if (isHidden())
        return;

    const int textWidth = fontMetrics().horizontalAdvance(m_text);
    const int moreWidth = fontMetrics().horizontalAdvance(u'…') + 4;
    // The latest ones matter most, so they get the space.
    int space = area.width() - 2 * Padding - textWidth - moreWidth - 8;
    int width = 2 * Padding + textWidth;
    m_first = count;
    while (m_first > 0 && itemWidth(m_first - 1) <= space) {
        --m_first;
        space -= itemWidth(m_first);
        width += itemWidth(m_first);
    }
    m_more = view.more_collected || m_first > 0;
    if (count)
        width += 8 + (m_more ? moreWidth : 0);

    QRect place(0, 0, width, Height);
    place.moveCenter(area.center());
    place.moveBottom(area.bottom() - 4);
    setGeometry(place);
    update();

    if (view.status_brief)
        m_timer.start(1500);
    else
        m_timer.stop();
}

void MessageBubble::paintEvent(QPaintEvent *)
{
    QPainter painter(this);
    painter.setRenderHint(QPainter::Antialiasing);
    painter.setPen(QColor(0x5a, 0x5d, 0x66));
    painter.setBrush(FieldColor);
    painter.drawRoundedRect(QRectF(rect()).adjusted(0.5, 0.5, -0.5, -0.5), Height / 2.0, Height / 2.0);

    int x = Padding;
    const uint32_t count = rs_count(GroupCollected);
    painter.setPen(MutedColor);
    if (m_more) {
        painter.drawText(QRect(x, 0, Height, Height), Qt::AlignLeft | Qt::AlignVCenter, QStringLiteral("…"));
        x += fontMetrics().horizontalAdvance(u'…') + 4;
    }
    if (m_first < count) {
        const uint32_t pixels = rs_prepare_images(GroupCollected, 0, count, devicePixelRatio());
        for (uint32_t i = m_first; i < count; ++i) {
            const QRect item(x, 0, itemWidth(i), Height);
            if (rs_is_kaomoji(GroupCollected, i)) {
                painter.setPen(TextColor);
                painter.drawText(item, Qt::AlignCenter, shortened(toQString(rs_image_text(GroupCollected, i))));
            } else {
                painter.save();
                drawEmoji(painter, GroupCollected, i, QRect(x, (Height - EmojiSize) / 2, EmojiSize, EmojiSize), pixels);
                painter.restore();
            }
            x += item.width();
        }
        x += 8;
    }
    painter.setPen(TextColor);
    painter.drawText(QRect(x, 0, width() - x, Height), Qt::AlignLeft | Qt::AlignVCenter, m_text);
}
