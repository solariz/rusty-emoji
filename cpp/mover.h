#pragma once

#include <LayerShellQt/Window>

#include <QPointF>
#include <QPointer>
#include <QScreen>
#include <QWidget>

#include <optional>

// Places the window on the screen and lets the user drag it. Wayland offers no such thing for our kind
// of window, so a drag changes its distance from the corner of the screen.
class Mover
{
public:
    explicit Mover(QWidget *window, int margin) : m_window(window), m_margin(margin) {}

    // Call it once before the window is shown. An empty `screen` means the middle of the active screen,
    // and so does a place that does not exist today.
    void place(const QString &screen, QPoint position);
    // The first frame is out, or the window is on another screen.
    void report();
    void painted();

    // Positions count from the corner of the window.
    void press(QPointF position);
    void move(QPointF position, bool isLast = false);
    void release(QPointF position);
    bool isDragging() const { return m_grip.has_value(); }

private:
    enum class State { Ready, Moved, Committed };

    QRect box() const { return QRect(QPoint(), m_window->size()).marginsRemoved(QMargins(m_margin, m_margin, m_margin, m_margin)); }
    QPoint centre(const QScreen &screen) const;
    bool isCentred() const { return m_layer->anchors() == LayerShellQt::Window::Anchors(); }
    void moveTo(QPoint position);
    void tell(const QScreen &screen, QPoint position, bool byUser) const;

    QWidget *m_window;
    int m_margin; // the shadow, which may leave the screen
    LayerShellQt::Window *m_layer = nullptr;
    QPointer<QScreen> m_screen; // on which the window was opened, positions count from it
    QPoint m_position;
    std::optional<QPointF> m_grip; // where the mouse holds the window
    bool m_hasMoved = false;
    State m_state = State::Ready;
};
