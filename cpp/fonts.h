// Which fonts Qt knows. It looks at all of them before the first frame, and some systems have thousands.
// So it gets only the interface font, and others once a text needs them.
#pragma once

#include <functional>

class QByteArray;
class QString;

// Call it before Qt asks for a font. May run on another thread. Looks only into these folders if the font is
// there, which takes half as long. `settings` are the files of fontconfig that matter for a single font.
void loadInterfaceFont(const QByteArray &family, const QByteArray &folders, const QByteArray &settings);

// The rest is for the main thread only.

// The window is complete, so there is time for more fonts.
void allowMoreFonts();
// Finds fonts for what the known ones lack, and repaints the window when they are there.
void needFonts(const QString &text);
// Calls it once there is no font left to wait for, which can be at once.
void whenFontsAreReady(std::function<void()> action);
