// The smaller parts of the window: search field, buttons and the floating message.
#pragma once

#include "ffi.h"

#include <QAbstractButton>
#include <QColor>
#include <QLineEdit>
#include <QTimer>
#include <QWidget>

// QLineEdit's own clear button searches the icon theme on disk.
class ClearButton : public QAbstractButton
{
public:
    explicit ClearButton(QWidget *parent);

protected:
    void paintEvent(QPaintEvent *event) override;
    void enterEvent(QEnterEvent *) override { update(); }
    void leaveEvent(QEvent *) override { update(); }
};

class SearchField : public QLineEdit
{
public:
    explicit SearchField(QWidget *parent);

    static constexpr int Height = 34;

protected:
    void paintEvent(QPaintEvent *event) override;
    void resizeEvent(QResizeEvent *event) override;

private:
    ClearButton m_clear;
};

// Buttons of the same size next to each other. They never take the keyboard focus.
class ButtonRow : public QWidget
{
public:
    ButtonRow(QWidget *parent, uint32_t group, QSize button, int gap);

    static constexpr int widthFor(int count, int buttonSize, int gap) { return count * (buttonSize + gap) - gap; }

protected:
    bool event(QEvent *event) override;
    void paintEvent(QPaintEvent *event) override;
    void mousePressEvent(QMouseEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void mouseReleaseEvent(QMouseEvent *event) override;
    void leaveEvent(QEvent *event) override;

    virtual void prepare() {}
    void setButtonSize(QSize size) { m_size = size; }
    virtual void paintButton(QPainter &painter, int index, const QRect &rect, bool hovered) = 0;

private:
    QRect buttonRect(int index) const;
    int buttonAt(const QPoint &position) const; // -1: none
    void setHovered(int index);

    uint32_t m_group;
    QSize m_size;
    int m_gap;
    int m_hovered = -1;
    int m_pressed = -1;
};

class TabRow : public ButtonRow
{
public:
    explicit TabRow(QWidget *parent);

    // The tabs share the whole width, also when there is one more for kaomoji.
    void refresh();

    static constexpr int Height = 36;

protected:
    void prepare() override;
    void paintButton(QPainter &painter, int index, const QRect &rect, bool hovered) override;
    void resizeEvent(QResizeEvent *) override { refresh(); }

private:
    uint32_t m_pixels = 0;
};

class ToneRow : public ButtonRow
{
public:
    explicit ToneRow(QWidget *parent);

    static constexpr int Size = 22;
    static constexpr int Gap = 8;
    static constexpr int Width = widthFor(6, Size, Gap);

protected:
    void paintButton(QPainter &painter, int index, const QRect &rect, bool hovered) override;
};

class GenderRow : public ButtonRow
{
public:
    explicit GenderRow(QWidget *parent);

    static constexpr int Size = 24;
    static constexpr int Gap = 6;
    static constexpr int Width = widthFor(3, Size, Gap);

protected:
    void paintButton(QPainter &painter, int index, const QRect &rect, bool hovered) override;
};

class GearButton : public ButtonRow
{
public:
    explicit GearButton(QWidget *parent);

    static constexpr int Size = SearchField::Height;

protected:
    void paintButton(QPainter &painter, int index, const QRect &rect, bool hovered) override;
};

// Floats over the lower end of the grid, and only while there is something to say. It shows the
// collected emojis and short messages. Clicks go through it.
class MessageBubble : public QWidget
{
public:
    explicit MessageBubble(QWidget *parent);

    // `area` is the place of the grid.
    void refresh(const QRect &area);

protected:
    void paintEvent(QPaintEvent *event) override;

private:
    static constexpr int Height = 32;
    static constexpr int Padding = 12;
    static constexpr int EmojiSize = 20;

    int itemWidth(uint32_t index) const;

    QTimer m_timer;
    QString m_text;
    uint32_t m_first = 0; // the first collected emoji that fits
    bool m_more = false;
};
