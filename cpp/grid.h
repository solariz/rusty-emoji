#pragma once

#include <QColor>
#include <QWidget>

#include <optional>

// One widget for all emojis. It paints only the visible ones and scrolls by whole rows, so that no
// row is ever cut off.
//
// For recents and favourites it has two parts, each with a header. The recents are one row that always
// stays in place, and only the favourites below scroll.
class Grid : public QWidget
{
public:
    explicit Grid(QWidget *parent);

    static constexpr int heightFor(int rows) { return rows * (CellSize + CellGap) - CellGap; }

    void showFromTop();
    void refresh(); // the content may have become shorter
    void focusCell(int cell);
    bool moveFocus(int right, int down); // false at the edge
    void movePage(int direction); // -1 or 1
    void moveToEnd(bool last);
    int focusedCell() const { return m_focused; }
    // Something floats over the last row. Scrolling then goes one row further, so that nothing stays hidden.
    void setCovered(bool covered);
    // The first frame leaves kaomoji out, because finding their fonts can take longer than all the rest.
    void needKaomojiFonts() const;
    void showKaomoji();
    // Loads the fonts of one kaomoji, which can take a few ms. Returns false if there is none.
    bool warmUp(int kaomoji) const;

protected:
    bool event(QEvent *event) override;
    void paintEvent(QPaintEvent *event) override;
    void wheelEvent(QWheelEvent *event) override;
    void mousePressEvent(QMouseEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void mouseReleaseEvent(QMouseEvent *event) override;
    void leaveEvent(QEvent *event) override;
    void focusInEvent(QFocusEvent *event) override;
    void focusOutEvent(QFocusEvent *event) override;

private:
    static constexpr int CellSize = 42;
    static constexpr int CellGap = 2;
    static constexpr int WideHeight = 37; // kaomoji, so that whole rows fill the grid as well
    static constexpr int ScrollBarWidth = 6;
    // Two headers are as high as one row, so that whole rows fill the grid as well.
    static constexpr int HeaderHeight = (CellSize + CellGap) / 2;

    int columns() const { return m_wide ? 1 : 9; }
    QSize cellSize() const;
    int rowPitch() const { return cellSize().height() + CellGap; }
    // The cells above the part that scrolls.
    int fixedCells() const { return qMax(0, m_recents); }
    int scrollTop() const { return m_recents < 0 ? 0 : 2 * HeaderHeight + CellSize + CellGap; }
    int rows() const; // in the part that scrolls
    int visibleRows() const { return (height() - scrollTop() + CellGap) / rowPitch(); }
    int freeRows() const { return visibleRows() - m_covered; }
    int lastTop() const { return qMax(0, rows() - freeRows()); }
    int left() const;
    QRect cellRect(int cell) const;
    int neighbour(int cell, int right, int down) const; // -1: none
    int cellAt(const QPoint &position) const; // -1: none
    QRectF scrollThumb() const; // empty if everything is visible
    bool isOnScrollBar(const QPoint &position) const;
    void scrollTo(int row);
    void dragThumb(qreal y);
    void readParts();
    void updateHover();
    void paintHeaders(QPainter &painter) const;
    QFont wideFont() const;
    void paintCells(QPainter &painter, const QRect &area, int first, int end);
    // Returns the colour behind the cell.
    QColor paintCellState(QPainter &painter, int cell, bool enterTarget) const;

    bool m_wide = false; // one kaomoji per row
    int m_recents = -1; // see UiView
    bool m_covered = false;
    bool m_showsKaomoji = false;
    int m_top = 0; // the first visible row
    int m_focused = 0;
    int m_hovered = -1;
    int m_pressed = -1;
    Qt::MouseButton m_pressedButton = Qt::NoButton;
    qreal m_wheel = 0; // less than a row
    std::optional<QPoint> m_mouse;
    std::optional<qreal> m_grip; // where the mouse holds the thumb
};
