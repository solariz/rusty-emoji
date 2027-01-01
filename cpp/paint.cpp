#include "paint.h"

#include <QAccessible>
#include <QPainter>
#include <QTextBoundaryFinder>
#include <QWidget>

#include <cmath>

QColor accentColor()
{
    return QColor::fromRgb(rs_view().accent);
}

QColor textOn(const QColor &background)
{
    // The luminance from the WCAG, which counts how bright colours look. At this limit, black and white
    // have the same contrast.
    constexpr double Limit = 0.179;
    const auto linear = [](double part) {
        return part <= 0.04045 ? part / 12.92 : std::pow((part + 0.055) / 1.055, 2.4);
    };
    const double luminance = 0.2126 * linear(background.redF()) + 0.7152 * linear(background.greenF())
        + 0.0722 * linear(background.blueF());
    return luminance > Limit ? Qt::black : Qt::white;
}

static bool s_verbose = false;

void setVerbose(bool verbose)
{
    s_verbose = verbose;
}

bool isVerbose()
{
    return s_verbose;
}

void say(const QString &text, bool isWarning)
{
    rs_log(toUtf8(text.toUtf8()), isWarning);
}

bool isAnnouncing()
{
    return QAccessible::isActive();
}

void announce(QWidget *widget, const QString &text)
{
    if (text.isEmpty() || !isAnnouncing())
        return;
    QAccessibleAnnouncementEvent event(widget, text);
    QAccessible::updateAccessibility(&event);
}

Utf8 toUtf8(const QByteArray &text)
{
    return {text.constData(), uint32_t(text.size())};
}

QString toQString(const Utf8 &text)
{
    return QString::fromUtf8(text.ptr, text.len);
}

QString shortened(const QString &kaomoji)
{
    constexpr int MaxLength = 6;
    QTextBoundaryFinder finder(QTextBoundaryFinder::Grapheme, kaomoji);
    for (int i = 0; i < MaxLength; ++i) {
        if (finder.toNextBoundary() < 0)
            return kaomoji;
    }
    const qsizetype end = finder.position();
    return end < kaomoji.size() ? kaomoji.left(end) + u'…' : kaomoji;
}

void drawEmoji(QPainter &painter, uint32_t group, uint32_t index, const QRect &target, uint32_t pixels)
{
    const uint8_t *data = rs_image(group, index);
    if (!data) {
        const QString text = toQString(rs_image_text(group, index));
        QFont font = painter.font();
        painter.setPen(TextColor);
        if (!rs_is_kaomoji(group, index)) {
            font.setPixelSize(group == GroupTabs ? 16 : target.height() * 3 / 4);
            painter.setFont(font);
            painter.drawText(target, Qt::AlignCenter, text);
            return;
        }
        // They are wider than an emoji, so they may use the whole cell, and shrink if that is not enough.
        const QString label = shortened(text);
        const QRect cell = target.adjusted(-4, 0, 4, 0);
        font.setPixelSize(12);
        const int width = QFontMetrics(font).horizontalAdvance(label);
        if (width > cell.width())
            font.setPixelSize(qMax(7, 12 * cell.width() / width));
        painter.setFont(font);
        painter.drawText(cell, Qt::AlignCenter | Qt::TextDontClip, label);
        return;
    }

    QImage image(data, int(pixels), int(pixels), int(pixels * 4), QImage::Format_ARGB32_Premultiplied);
    if (target.width() != ImageSize) {
        painter.setRenderHint(QPainter::SmoothPixmapTransform);
        painter.drawImage(target, image);
        return;
    }
    // With a scale such as 125 %, the cell can start between two pixels of the screen. The image
    // would get blurred or lose a line there, so it moves to the nearest whole pixel.
    const QTransform toScreen = painter.deviceTransform();
    const QPointF half(pixels / 2.0, pixels / 2.0);
    const QPoint corner = (toScreen.map(QRectF(target).center()) - half).toPoint();
    image.setDevicePixelRatio(painter.device()->devicePixelRatio());
    painter.drawImage(toScreen.inverted().map(QPointF(corner)), image);
}

void paintHeader(QPainter &painter, QFont font, const QRect &line, const QString &title)
{
    font.setPixelSize(10);
    font.setLetterSpacing(QFont::AbsoluteSpacing, 1);
    painter.setFont(font);
    const int half = (line.width() - painter.fontMetrics().horizontalAdvance(title)) / 2 - 10;
    painter.fillRect(line.x(), line.center().y(), half, 1, BorderColor);
    painter.fillRect(line.right() + 1 - half, line.center().y(), half, 1, BorderColor);
    painter.setPen(MutedColor);
    painter.drawText(line, Qt::AlignCenter, title);
}

QImage makeShadow(const QSize &window, int margin, int radius, qreal scale)
{
    constexpr qreal Opacity = 0.47;
    constexpr qreal Blur = 10; // standard deviation, which looks like a blur of 20
    constexpr qreal Down = 4;

    const QSize size = (QSizeF(window) * scale).toSize();
    QImage image(size, QImage::Format_ARGB32_Premultiplied);
    image.fill(Qt::transparent);
    image.setDevicePixelRatio(scale);

    const QPointF center(window.width() / 2.0, window.height() / 2.0);
    const QPointF straight(center.x() - margin - radius, center.y() - margin - radius);
    const auto alpha = [&](int x, int y) {
        const QPointF point((x + 0.5) / scale, (y + 0.5) / scale);
        // Distance to the edge of the shifted box, negative inside.
        const qreal dx = std::abs(point.x() - center.x()) - straight.x();
        const qreal dy = std::abs(point.y() - Down - center.y()) - straight.y();
        const qreal distance =
            std::hypot(qMax(dx, 0.0), qMax(dy, 0.0)) + qMin(qMax(dx, dy), 0.0) - radius;
        // The margin is narrower than the blur, so without this the shadow would end in a hard line.
        const qreal toEdge = qMin(qMin(point.x(), window.width() - point.x()),
                                  qMin(point.y(), window.height() - point.y()));
        const qreal fade = qBound(0.0, toEdge / margin, 1.0);
        const qreal strength = Opacity * 0.5 * std::erfc(distance / (Blur * M_SQRT2));
        return uint(std::lround(255 * strength * fade * fade * (3 - 2 * fade)));
    };

    // Everything but the corners repeats, and the middle is hidden behind the box.
    const int corner = int(std::ceil((margin + radius + Down) * scale));
    const int edge = int(std::ceil((margin + 1) * scale));
    for (int y = 0; y < size.height(); ++y) {
        auto *line = reinterpret_cast<QRgb *>(image.scanLine(y));
        const bool isCorner = y < corner || y >= size.height() - corner;
        if (!isCorner && y > corner) {
            std::copy_n(reinterpret_cast<const QRgb *>(image.constScanLine(y - 1)), size.width(), line);
            continue;
        }
        const int columns = isCorner ? corner : edge;
        for (int x = 0; x < columns; ++x) {
            line[x] = qRgba(0, 0, 0, int(alpha(x, y)));
            line[size.width() - 1 - x] = qRgba(0, 0, 0, int(alpha(size.width() - 1 - x, y)));
        }
        if (isCorner)
            std::fill(line + corner, line + size.width() - corner, qRgba(0, 0, 0, int(alpha(corner, y))));
    }
    return image;
}
