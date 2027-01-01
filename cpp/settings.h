#pragma once

#include "widgets.h"

#include <QWidget>

// Takes the place of the grid while the settings are open. It has three pages: the settings, whose
// rows come from Rust, a help, and the licences.
class SettingsPanel : public QWidget
{
public:
    explicit SettingsPanel(QWidget *parent);

    void open(); // starts with the first page
    void takeFocus();
    void refresh();
    // Returns whether the key was used.
    bool handleKey(int key, bool isRepeated);

protected:
    void paintEvent(QPaintEvent *event) override;
    void mousePressEvent(QMouseEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void mouseReleaseEvent(QMouseEvent *event) override;
    void leaveEvent(QEvent *event) override;
    void resizeEvent(QResizeEvent *event) override;
    void focusInEvent(QFocusEvent *) override { update(); }
    void focusOutEvent(QFocusEvent *) override { update(); }

private:
    enum Page { Options, Help, About, PageCount };
    // A place for mouse and keyboard: a row, the link on the about page, or one of the pages.
    static constexpr int LinkRow = 0;
    static constexpr int PagesRow = -1;
    static constexpr int Nothing = -10;
    static constexpr int pageTarget(int page) { return -2 - page; }

    QRect pageRect(int page) const;
    QRect rowRect(int row) const;
    QRect linkRect() const;
    int lastRow() const; // of this page
    void openLink();
    QRect arrowRect(int row, bool right) const;
    int targetAt(const QPoint &position) const;
    void setPage(int page);
    void setHovered(int target);
    void announceFocus();
    void paintPages(QPainter &painter);
    void paintRow(QPainter &painter, int row);
    void paintHelp(QPainter &painter);
    void paintAbout(QPainter &painter);

    ToneRow m_tones;
    GenderRow m_genders;
    int m_page = Options;
    int m_row = 0; // has the keyboard focus, or PagesRow
    int m_hovered = Nothing;
    int m_pressed = Nothing;
};
