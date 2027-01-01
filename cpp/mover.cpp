#include "mover.h"

#include "paint.h"

#include <QGuiApplication>
#include <QWindow>

using Layer = LayerShellQt::Window;

namespace {

// Smaller movements are a click.
constexpr int DragStart = 4;

} // namespace

void Mover::place(const QString &screen, QPoint position)
{
    m_window->winId(); // creates windowHandle()
    m_layer = Layer::get(m_window->windowHandle());
    m_layer->setScope(QStringLiteral("rusty-emoji"));
    m_layer->setLayer(Layer::LayerTop);
    m_layer->setKeyboardInteractivity(Layer::KeyboardInteractivityOnDemand);
    m_layer->setExclusiveZone(-1);

    for (QScreen *known : QGuiApplication::screens()) {
        if (known->name() != screen)
            continue;
        if (!QRect(QPoint(), known->size()).contains(box().translated(position)))
            break;
        m_screen = known;
        m_position = position;
        m_window->windowHandle()->setScreen(known);
        m_layer->setScreen(known);
        m_layer->setAnchors({Layer::AnchorTop, Layer::AnchorLeft});
        m_layer->setMargins(QMargins(position.x(), position.y(), 0, 0));
        return;
    }
    if (!screen.isEmpty() && isVerbose())
        say(QStringLiteral("the saved place on %1 does not exist today").arg(screen), true);
    // Without anchors, the compositor centres the window.
    m_layer->setAnchors(Layer::Anchors());
    m_layer->setWantsToBeOnActiveScreen(true);
}

QPoint Mover::centre(const QScreen &screen) const
{
    const QSize space = screen.size() - m_window->size();
    return QPoint(space.width() / 2, space.height() / 2);
}

void Mover::report()
{
    if (m_hasMoved)
        return;
    if (isCentred()) {
        m_screen = m_window->windowHandle()->screen();
        if (m_screen)
            m_position = centre(*m_screen);
    }
    if (m_screen)
        tell(*m_screen, m_position, false);
}

void Mover::tell(const QScreen &screen, QPoint position, bool byUser) const
{
    const QByteArray name = screen.name().toUtf8();
    rs_on_placed(toUtf8(name), position.x(), position.y(), byUser);
}

void Mover::press(QPointF position)
{
    if (!isCentred() || m_screen)
        m_grip = position;
    m_hasMoved = false;
}

// The mouse positions count from the window, so they are wrong while the compositor has not moved it
// yet. We therefore wait until it has shown the last step.
void Mover::move(QPointF position, bool isLast)
{
    if (!m_grip || m_state != State::Ready)
        return;
    QPoint way = (position - *m_grip).toPoint();
    // The mouse positions are rounded, so single pixels can go back and forth. They wait for the end.
    if (!isLast) {
        if (qAbs(way.x()) == 1)
            way.setX(0);
        if (qAbs(way.y()) == 1)
            way.setY(0);
    }
    if (way.isNull() || (!m_hasMoved && way.manhattanLength() < DragStart))
        return;
    m_hasMoved = true;
    moveTo(m_position + way);
}

void Mover::moveTo(QPoint position)
{
    m_position = position;
    m_layer->setMargins(QMargins(position.x(), position.y(), 0, 0));
    m_layer->setAnchors({Layer::AnchorTop, Layer::AnchorLeft});
    m_state = State::Moved;
    m_window->update(); // sends it
}

void Mover::painted()
{
    if (m_state == State::Moved) {
        m_state = State::Committed;
        // The next paint comes after the compositor has shown this one.
        QMetaObject::invokeMethod(m_window, [this] { m_window->update(); }, Qt::QueuedConnection);
    } else {
        m_state = State::Ready;
    }
}

void Mover::release(QPointF position)
{
    move(position, true);
    m_grip.reset();
    if (!m_hasMoved || !m_screen)
        return;

    // It may be on another screen now, and it must not get lost outside.
    const QPoint corner = m_screen->geometry().topLeft();
    QRect place = box().translated(corner + m_position);
    const QScreen *screen = QGuiApplication::screenAt(place.center());
    if (!screen)
        screen = m_screen;
    const QRect limits = screen->geometry();
    place.moveLeft(qBound(limits.left(), place.left(), qMax(limits.left(), limits.right() + 1 - place.width())));
    place.moveTop(qBound(limits.top(), place.top(), qMax(limits.top(), limits.bottom() + 1 - place.height())));
    const QPoint target = place.topLeft() - QPoint(m_margin, m_margin);
    if (target - corner != m_position)
        moveTo(target - corner);
    tell(*screen, target - limits.topLeft(), true);
}
