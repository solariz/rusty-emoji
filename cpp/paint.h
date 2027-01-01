// Colours and painting shared by all widgets.
#pragma once

#include "ffi.h"

#include <QColor>
#include <QFont>
#include <QImage>
#include <QRect>
#include <QString>

class QPainter;
class QWidget;

constexpr QColor BoxColor(0x2b, 0x2d, 0x31);
constexpr QColor BorderColor(0x3f, 0x41, 0x47);
constexpr QColor FieldColor(0x1e, 0x1f, 0x22);
constexpr QColor TextColor(0xdb, 0xde, 0xe1);
constexpr QColor MutedColor(0x8b, 0x8d, 0x93);
constexpr QColor HoverColor(255, 255, 255, 20); // 8 %

// The size for which the images are made. Anything else is scaled while painting.
constexpr int ImageSize = 32;

// Can change while the window is open.
QColor accentColor();
// Black or white, whatever is easier to read.
QColor textOn(const QColor &background);

QString toQString(const Utf8 &text);
// Valid as long as `text`.
Utf8 toUtf8(const QByteArray &text);

// For --verbose. Build the text only if isVerbose().
void setVerbose(bool verbose);
bool isVerbose();
void say(const QString &text, bool isWarning = false);

// Qt asks D-Bus several questions before the first frame, mainly for screen readers, and waits for each answer.
// So it gets an address that leads nowhere. Call it before Qt starts.
void hideDBus();
// Call it before we start another program, which would inherit that address.
void restoreDBus();

// Tells a screen reader, which cannot see what we paint ourselves. Does nothing while D-Bus is hidden.
bool isAnnouncing(); // whether a screen reader is there
void announce(QWidget *widget, const QString &text);

// Kaomoji are cut to 6 characters where they take the place of an emoji.
QString shortened(const QString &kaomoji);

// Needs rs_prepare_images(), which returns `pixels`. Kaomoji, and emojis without an image, are painted
// as text.
void drawEmoji(QPainter &painter, uint32_t group, uint32_t index, const QRect &target, uint32_t pixels);

// A small title with a line on both sides.
void paintHeader(QPainter &painter, QFont font, const QRect &line, const QString &title);

// The shadow of a rounded box that leaves `margin` free on each side of the window. Holds only the corners and
// one pixel between them, because most of a whole image would be empty.
QImage makeShadow(const QSize &window, int margin, int radius, qreal scale);
void paintShadow(QPainter &painter, const QImage &shadow, const QSize &window, qreal scale);
