#include "paint.h"

#include "fonts.h"

#include <QAccessible>
#include <QPainter>
#include <QTextBoundaryFinder>
#include <QWidget>

#include <array>
#include <cmath>
#include <optional>

// The shadow is this much lower than the box.
constexpr qreal ShadowDown = 4;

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

constexpr char DBusAddress[] = "DBUS_SESSION_BUS_ADDRESS";
static std::optional<QByteArray> s_hiddenAddress; // null if there was none

void hideDBus()
{
    // These input methods cannot be reached in another way, and nobody could type without them.
    for (const char *variable : {"QT_IM_MODULE", "QT_IM_MODULES"}) {
        const QByteArray modules = qgetenv(variable);
        if (modules.contains("ibus") || modules.contains("fcitx"))
            return;
    }
    s_hiddenAddress = qgetenv(DBusAddress);
    // Not unset, because Qt would then look for D-Bus in its usual place.
    qputenv(DBusAddress, "disabled:");
}

void restoreDBus()
{
    if (!s_hiddenAddress)
        return;
    if (s_hiddenAddress->isNull())
        qunsetenv(DBusAddress);
    else
        qputenv(DBusAddress, *s_hiddenAddress);
    s_hiddenAddress.reset();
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
        needFonts(text);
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

// How far the corners of the shadow reach. Between them, it repeats.
static int shadowCorner(int margin, int radius, qreal scale)
{
    return int(std::ceil((margin + radius + ShadowDown) * scale));
}

QImage makeShadow(const QSize &window, int margin, int radius, qreal scale)
{
    constexpr qreal Opacity = 0.47;
    constexpr qreal Blur = 10; // standard deviation, which looks like a blur of 20

    const int height = (QSizeF(window) * scale).toSize().height();
    const QPointF center(window.width() / 2.0, window.height() / 2.0);
    const QPointF straight(center.x() - margin - radius, center.y() - margin - radius);
    // Not std::hypot(), which takes several times as long. This is the slowest part of the first frame.
    const auto toBox = [radius](qreal dx, qreal dy) {
        const qreal right = qMax(dx, 0.0);
        const qreal down = qMax(dy, 0.0);
        return std::sqrt(right * right + down * down) + qMin(qMax(dx, dy), 0.0) - radius;
    };
    const auto alpha = [&](int x, int y) {
        const QPointF point((x + 0.5) / scale, (y + 0.5) / scale);
        const qreal dx = std::abs(point.x() - center.x()) - straight.x();
        // Nobody sees what is behind the box. Two pixels of its soft edge are enough.
        if (toBox(dx, std::abs(point.y() - center.y()) - straight.y()) < -2)
            return 0;
        // Distance to the edge of the shifted box, negative inside.
        const qreal distance = toBox(dx, std::abs(point.y() - ShadowDown - center.y()) - straight.y());
        // The margin is narrower than the blur, so without this the shadow would end in a hard line.
        const qreal toEdge = qMin(qMin(point.x(), window.width() - point.x()),
                                  qMin(point.y(), window.height() - point.y()));
        const qreal fade = qBound(0.0, toEdge / margin, 1.0);
        const qreal strength = Opacity * 0.5 * std::erfc(distance / (Blur * M_SQRT2));
        return int(std::lround(255 * strength * fade * fade * (3 - 2 * fade)));
    };

    const int corner = shadowCorner(margin, radius, scale);
    const int side = 2 * corner + 1;
    QImage image(side, side, QImage::Format_ARGB32_Premultiplied);
    for (int y = 0; y < side; ++y) {
        auto *line = reinterpret_cast<QRgb *>(image.scanLine(y));
        // The lower corners are at the other end of the window.
        const int windowY = y <= corner ? y : height - side + y;
        // Both sides are the same.
        for (int x = 0; x <= corner; ++x)
            line[x] = line[side - 1 - x] = qRgba(0, 0, 0, alpha(x, windowY));
    }
    return image;
}

void paintShadow(QPainter &painter, const QImage &shadow, const QSize &window, qreal scale)
{
    const QSize size = (QSizeF(window) * scale).toSize();
    const int corner = shadow.width() / 2;
    // In pixels: where each part starts in the window and in the image, and its size in both.
    struct Part {
        int to, from, toSize, fromSize;
    };
    const auto parts = [corner](int length) {
        return std::array{Part{0, 0, corner, corner}, Part{corner, corner, length - 2 * corner, 1},
                          Part{length - corner, corner + 1, corner, corner}};
    };
    for (const Part &row : parts(size.height())) {
        for (const Part &column : parts(size.width())) {
            // The middle is behind the box.
            if (row.fromSize == 1 && column.fromSize == 1)
                continue;
            const QRectF target(column.to / scale, row.to / scale, column.toSize / scale, row.toSize / scale);
            painter.drawImage(target, shadow, QRectF(column.from, row.from, column.fromSize, row.fromSize));
        }
    }
}
