#pragma once

#include <QQuickImageProvider>

/// Serves `image://theme/<icon-name>` by resolving icons from the active icon
/// theme (breeze, falling back to hicolor / the Mzansi mark).
class ThemeImageProvider final : public QQuickImageProvider
{
public:
    ThemeImageProvider();

    QImage requestImage(const QString &id, QSize *size, const QSize &requestedSize) override;
};
