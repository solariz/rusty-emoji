#include "grid.h"

#include "fonts.h"
#include "paint.h"

#include <QElapsedTimer>
#include <QHelpEvent>
#include <QPainter>
#include <QToolTip>
#include <QWheelEvent>

namespace {

constexpr int RowsPerWheelStep = 2;
constexpr int WheelStep = 120;
constexpr qreal MinThumbHeight = 24;
// Easier to hit than the 6 px that are painted.
constexpr int ScrollBarGrip = 12;

int cellCount()
{
    return int(rs_count(GroupGrid));
}

QFont sized(QFont font, int pixels)
{
    font.setPixelSize(pixels);
    return font;
}

} // namespace

Grid::Grid(QWidget *parent)
    : QWidget(parent)
{
    setMouseTracking(true);
    setAttribute(Qt::WA_OpaquePaintEvent);
}

void Grid::showFromTop()
{
    readParts();
    m_top = 0;
    m_focused = 0;
    m_wheel = 0;
    m_pressed = -1;
    updateHover();
    update();
}

void Grid::readParts()
{
    const UiView view = rs_view();
    m_wide = view.wide_rows;
    m_recents = view.recent_cells;
}

void Grid::refresh()
{
    readParts();
    m_focused = qBound(0, m_focused, qMax(0, cellCount() - 1));
    m_top = qMin(m_top, lastTop());
    updateHover();
    update();
}

void Grid::setCovered(bool covered)
{
    if (covered == m_covered)
        return;
    m_covered = covered;
    m_top = qMin(m_top, lastTop());
    update();
}

void Grid::needKaomojiFonts() const
{
    for (int cell = 0; cell < cellCount(); ++cell) {
        if (rs_is_kaomoji(GroupGrid, uint32_t(cell)))
            needFonts(toQString(rs_image_text(GroupGrid, uint32_t(cell))));
    }
}

void Grid::showKaomoji()
{
    m_showsKaomoji = true;
    for (int cell = 0; cell < cellCount(); ++cell) {
        if (rs_is_kaomoji(GroupGrid, uint32_t(cell)))
            update(cellRect(cell));
    }
}

QFont Grid::wideFont() const
{
    return sized(font(), 15);
}

bool Grid::warmUp(int kaomoji) const
{
    const QString text = toQString(rs_kaomoji(uint32_t(kaomoji)));
    if (text.isEmpty())
        return false;
    // Painting it also fills Qt's store of painted characters.
    QImage image(QSize(200, WideHeight) * devicePixelRatio(), QImage::Format_ARGB32_Premultiplied);
    image.setDevicePixelRatio(devicePixelRatio());
    image.fill(BoxColor);
    QPainter painter(&image);
    painter.setFont(wideFont());
    painter.setPen(TextColor);
    painter.drawText(QRect(0, 0, 200, WideHeight), Qt::AlignVCenter | Qt::AlignLeft, text);
    return true;
}

void Grid::focusCell(int cell)
{
    m_focused = qBound(0, cell, qMax(0, cellCount() - 1));
    // The mouse may rest on another cell. Only one should stand out, until the mouse moves again.
    m_mouse.reset();
    updateHover();
    if (m_focused >= fixedCells()) {
        const int row = (m_focused - fixedCells()) / columns();
        scrollTo(qBound(row - freeRows() + 1, m_top, row));
    }
    if (hasFocus() && isAnnouncing())
        announce(this, toQString(rs_tooltip(GroupGrid, uint32_t(m_focused))));
    update();
}

int Grid::neighbour(int cell, int right, int down) const
{
    const int fixed = fixedCells();
    const bool inFixed = cell < fixed;
    const int column = (inFixed ? cell : cell - fixed) % columns();
    if (right) {
        if (column + right < 0 || column + right >= columns())
            return -1;
        cell += right;
        if ((cell < fixed) != inFixed)
            return -1;
    } else if (inFixed) {
        if (down < 0 || cellCount() == fixed)
            return -1;
        cell = qMin(fixed + column, cellCount() - 1);
    } else if (fixed && down < 0 && cell - fixed < columns()) {
        cell = qMin(column, fixed - 1);
    } else {
        cell += down * columns();
        if (cell < fixed)
            return -1;
    }
    return cell >= 0 && cell < cellCount() ? cell : -1;
}

bool Grid::moveFocus(int right, int down)
{
    const int cell = neighbour(m_focused, right, down);
    if (cell < 0)
        return false;
    focusCell(cell);
    return true;
}

void Grid::movePage(int direction)
{
    int cell = m_focused;
    for (int row = 0; row < freeRows(); ++row) {
        const int next = neighbour(cell, 0, direction);
        if (next < 0)
            break;
        cell = next;
    }
    focusCell(cell);
}

void Grid::moveToEnd(bool last)
{
    focusCell(last ? cellCount() - 1 : 0);
}

bool Grid::event(QEvent *event)
{
    if (event->type() != QEvent::ToolTip)
        return QWidget::event(event);
    const auto *help = static_cast<QHelpEvent *>(event);
    const int cell = cellAt(help->pos());
    const QString name = cell < 0 ? QString() : toQString(rs_tooltip(GroupGrid, uint32_t(cell)));
    needFonts(name);
    if (name.isEmpty())
        QToolTip::hideText();
    else
        QToolTip::showText(help->globalPos(), name, this, cellRect(cell));
    return true;
}

void Grid::paintEvent(QPaintEvent *event)
{
    QElapsedTimer timer;
    timer.start();
    QPainter painter(this);
    const QRect area = event->rect();
    painter.fillRect(area, BoxColor);

    if (m_recents >= 0) {
        paintHeaders(painter);
        paintCells(painter, area, 0, m_recents);
    } else if (!cellCount()) {
        painter.setFont(sized(font(), 13));
        painter.setPen(MutedColor);
        painter.drawText(rect(), Qt::AlignCenter, toQString(rs_text(TextEmpty)));
    }
    const int firstRow = m_top + qMax(0, area.top() - scrollTop()) / rowPitch();
    const int lastRow = m_top + (area.bottom() - scrollTop()) / rowPitch();
    if (area.bottom() >= scrollTop())
        paintCells(painter, area, fixedCells() + firstRow * columns(),
                   qMin(cellCount(), fixedCells() + (lastRow + 1) * columns()));

    const QRectF thumb = scrollThumb();
    if (!thumb.isEmpty()) {
        const bool active = m_grip || (m_mouse && isOnScrollBar(*m_mouse));
        painter.setRenderHint(QPainter::Antialiasing);
        painter.setPen(Qt::NoPen);
        painter.setBrush(active ? MutedColor : BorderColor);
        painter.drawRoundedRect(thumb, ScrollBarWidth / 2.0, ScrollBarWidth / 2.0);
    }
    if (isVerbose() && area == rect()) {
        const double time = double(timer.nsecsElapsed()) / 1e6;
        constexpr double Limit = 8;
        say(QStringLiteral("painted the grid: %1 ms%2").arg(time, 0, 'f', 2).arg(time > Limit ? u", SLOW" : u""),
            time > Limit);
    }
}

void Grid::paintHeaders(QPainter &painter) const
{
    const auto header = [&](int y, uint32_t text) {
        const QRect line(left(), y, columns() * (CellSize + CellGap) - CellGap, HeaderHeight);
        paintHeader(painter, font(), line, toQString(rs_text(text)));
    };
    const int recentsTop = HeaderHeight;
    header(0, TextHeaderRecent);
    header(recentsTop + CellSize + CellGap, TextHeaderFavourites);

    painter.setFont(sized(font(), 13));
    if (!m_recents)
        painter.drawText(QRect(0, recentsTop, width(), CellSize), Qt::AlignCenter, toQString(rs_text(TextNoRecents)));
    if (cellCount() == m_recents)
        painter.drawText(rect().adjusted(0, scrollTop(), 0, 0), Qt::AlignCenter, toQString(rs_text(TextNoFavourites)));
}

void Grid::paintCells(QPainter &painter, const QRect &area, int first, int end)
{
    if (first >= end)
        return;
    const bool enterTarget = rs_view().enter_target && !hasFocus();
    // The kaomoji tab has no images.
    const uint32_t pixels
        = m_wide ? 0 : rs_prepare_images(GroupGrid, uint32_t(first), uint32_t(end - first), devicePixelRatio());
    const QFont textFont = wideFont();
    constexpr int inset = (CellSize - ImageSize) / 2;
    for (int cell = first; cell < end; ++cell) {
        const QRect rect = cellRect(cell);
        if (!rect.intersects(area))
            continue;
        const QColor background = paintCellState(painter, cell, enterTarget && cell == 0);
        if (m_wide) {
            painter.setFont(textFont);
            painter.setPen(background == BoxColor ? TextColor : textOn(background));
            const QString text = toQString(rs_image_text(GroupGrid, uint32_t(cell)));
            needFonts(text);
            painter.drawText(rect.adjusted(10, 0, -10, 0), Qt::AlignVCenter | Qt::AlignLeft, text);
        } else if (m_showsKaomoji || !rs_is_kaomoji(GroupGrid, uint32_t(cell))) {
            drawEmoji(painter, GroupGrid, uint32_t(cell), rect.adjusted(inset, inset, -inset, -inset), pixels);
        }
    }
}

QColor Grid::paintCellState(QPainter &painter, int cell, bool enterTarget) const
{
    const bool focused = hasFocus() && cell == m_focused;
    if (!enterTarget && !focused && cell != m_hovered)
        return BoxColor;
    const QColor accent = accentColor();
    // Mixed by hand, because the text on it depends on the result.
    const double strength = focused ? 0.65 : cell == m_hovered ? 0.4 : 0.18;
    const auto mix = [&](int from, int to) { return qRound(from + (to - from) * strength); };
    const QColor fill(mix(BoxColor.red(), accent.red()), mix(BoxColor.green(), accent.green()),
                      mix(BoxColor.blue(), accent.blue()));
    const QColor border = focused || enterTarget ? accent : fill;
    painter.save();
    painter.setRenderHint(QPainter::Antialiasing);
    painter.setPen(border);
    painter.setBrush(fill);
    painter.drawRoundedRect(QRectF(cellRect(cell)).adjusted(0.5, 0.5, -0.5, -0.5), 6, 6);
    painter.restore();
    return fill;
}

void Grid::wheelEvent(QWheelEvent *event)
{
    event->accept();
    // Touchpads report pixels, wheels report steps.
    const int pixels = event->pixelDelta().y();
    const qreal moved = pixels ? pixels / qreal(rowPitch())
                               : event->angleDelta().y() * RowsPerWheelStep / qreal(WheelStep);
    // A new direction counts at once.
    if (moved * m_wheel < 0)
        m_wheel = 0;
    m_wheel += moved;
    const int whole = int(m_wheel);
    m_wheel -= whole;
    if (whole)
        scrollTo(m_top - whole);
}

void Grid::mousePressEvent(QMouseEvent *event)
{
    const QPoint position = event->position().toPoint();
    if (isOnScrollBar(position)) {
        if (event->button() == Qt::LeftButton) {
            const QRectF thumb = scrollThumb();
            const qreal y = event->position().y();
            m_grip = y >= thumb.top() && y < thumb.bottom() ? y - thumb.top() : thumb.height() / 2;
            dragThumb(y);
        }
        return;
    }
    m_pressed = cellAt(position);
    m_pressedButton = event->button();
    // The window can be moved from here.
    if (m_pressed < 0)
        event->ignore();
}

void Grid::mouseMoveEvent(QMouseEvent *event)
{
    m_mouse = event->position().toPoint();
    if (m_grip)
        dragThumb(event->position().y());
    updateHover();
}

void Grid::mouseReleaseEvent(QMouseEvent *event)
{
    if (m_grip) {
        m_grip.reset();
        update();
        return;
    }
    const int cell = cellAt(event->position().toPoint());
    const bool clicked = cell >= 0 && cell == m_pressed && event->button() == m_pressedButton;
    m_pressed = -1;
    const bool right = event->button() == Qt::RightButton;
    if (clicked && (right || event->button() == Qt::LeftButton))
        rs_on_click(GroupGrid, uint32_t(cell), right, event->modifiers().testFlag(Qt::ShiftModifier));
}

void Grid::leaveEvent(QEvent *)
{
    m_mouse.reset();
    updateHover();
}

void Grid::focusInEvent(QFocusEvent *)
{
    focusCell(m_focused);
}

void Grid::focusOutEvent(QFocusEvent *)
{
    update();
}

int Grid::rows() const
{
    return (cellCount() - fixedCells() + columns() - 1) / columns();
}

int Grid::left() const
{
    return m_wide ? 0 : (width() - ScrollBarWidth - columns() * (CellSize + CellGap)) / 2;
}

QSize Grid::cellSize() const
{
    return m_wide ? QSize(width() - 2 * ScrollBarWidth, WideHeight) : QSize(CellSize, CellSize);
}

QRect Grid::cellRect(int cell) const
{
    const QSize size = cellSize();
    const bool isFixed = cell < fixedCells();
    const int place = isFixed ? cell : cell - fixedCells();
    const int x = left() + place % columns() * (size.width() + CellGap);
    const int y = isFixed ? HeaderHeight : scrollTop() + (place / columns() - m_top) * rowPitch();
    return QRect(QPoint(x, y), size);
}

int Grid::cellAt(const QPoint &position) const
{
    if (!rect().contains(position) || position.x() < left())
        return -1;
    const int column = (position.x() - left()) / (cellSize().width() + CellGap);
    if (column >= columns())
        return -1;
    const bool isFixed = position.y() < scrollTop();
    const int row = isFixed ? 0 : m_top + (position.y() - scrollTop()) / rowPitch();
    const int cell = isFixed ? column : fixedCells() + row * columns() + column;
    const int end = isFixed ? fixedCells() : cellCount();
    return cell < end && cellRect(cell).contains(position) ? cell : -1;
}

QRectF Grid::scrollThumb() const
{
    const int last = lastTop();
    if (!last)
        return QRectF();
    const int way = height() - scrollTop();
    const qreal thumb = qMax(MinThumbHeight, way * qreal(freeRows()) / rows());
    const qreal y = scrollTop() + (way - thumb) * m_top / last;
    return QRectF(width() - ScrollBarWidth, y, ScrollBarWidth, thumb);
}

bool Grid::isOnScrollBar(const QPoint &position) const
{
    return position.x() >= width() - ScrollBarGrip && position.y() >= scrollTop() && lastTop() > 0;
}

void Grid::scrollTo(int row)
{
    row = qBound(0, row, lastTop());
    if (row == m_top)
        return;
    m_top = row;
    m_pressed = -1;
    updateHover();
    update();
}

void Grid::dragThumb(qreal y)
{
    const qreal way = height() - scrollTop() - scrollThumb().height();
    if (way > 0)
        scrollTo(qRound((y - scrollTop() - *m_grip) / way * lastTop()));
    update();
}

void Grid::updateHover()
{
    const int cell = m_mouse && !m_grip ? cellAt(*m_mouse) : -1;
    if (cell != m_hovered) {
        if (m_hovered >= 0)
            update(cellRect(m_hovered));
        if (cell >= 0)
            update(cellRect(cell));
        m_hovered = cell;
    }
    // The thumb lights up under the mouse.
    update(width() - ScrollBarWidth, 0, ScrollBarWidth, height());
}
