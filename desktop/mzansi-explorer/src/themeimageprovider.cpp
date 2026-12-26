#include "themeimageprovider.hpp"

#include <QIcon>
#include <QImage>
#include <QPainter>
#include <QPixmap>

namespace
{
QImage placeholder(int size, const QString &label)
{
    QImage image(size, size, QImage::Format_ARGB32_Premultiplied);
    image.fill(Qt::transparent);
    QPainter painter(&image);
    painter.setRenderHint(QPainter::Antialiasing, true);
    painter.setPen(Qt::NoPen);
    painter.setBrush(QColor(QStringLiteral("#1b998b")));
    painter.drawRoundedRect(QRectF(0, 0, size, size), size * 0.22, size * 0.22);
    painter.setBrush(QColor(QStringLiteral("#f4b942")));
    painter.drawEllipse(QPointF(size * 0.5, size * 0.44), size * 0.18, size * 0.18);
    painter.setPen(QPen(QColor(QStringLiteral("#f4f1de")), qMax(2.0, size * 0.06)));
    QFont font = painter.font();
    font.setBold(true);
    font.setPixelSize(qMax(10, static_cast<int>(size * 0.30)));
    painter.setFont(font);
    painter.drawText(QRectF(0, size * 0.56, size, size * 0.34), Qt::AlignHCenter | Qt::AlignVCenter, label);
    return image;
}
} // namespace

ThemeImageProvider::ThemeImageProvider()
    : QQuickImageProvider(QQuickImageProvider::Image)
{
}

QImage ThemeImageProvider::requestImage(const QString &id, QSize *size, const QSize &requestedSize)
{
    int pixels = 64;
    if (requestedSize.width() > 0 && requestedSize.height() > 0) {
        pixels = qMin(requestedSize.width(), requestedSize.height());
    } else if (requestedSize.width() > 0) {
        pixels = requestedSize.width();
    }
    pixels = qBound(16, pixels, 256);

    QString iconName = id.section(QLatin1Char('?'), 0, 0).trimmed();
    if (iconName.isEmpty()) {
        iconName = QStringLiteral("application-x-executable");
    }

    // KFilePlacesModel and KFileItem often report monochrome "-symbolic" icon
    // names (meant to be recoloured by the widget style). On the dark Mzansi
    // surfaces those glyphs are nearly invisible, so prefer the regular
    // coloured icon of the same name and only fall back to the symbolic one.
    QString lookupName = iconName;
    if (lookupName.endsWith(QLatin1String("-symbolic"))) {
        lookupName.chop(9);
    }
    QIcon icon = QIcon::fromTheme(lookupName);
    if (icon.isNull()) {
        icon = QIcon::fromTheme(iconName);
    }
    if (icon.isNull()) {
        icon = QIcon::fromTheme(QStringLiteral("mzansi-logo"));
    }
    if (icon.isNull()) {
        icon = QIcon::fromTheme(QStringLiteral("application-x-executable"));
    }

    QImage image;
    if (!icon.isNull()) {
        // Ask for a reasonably large pixmap so the icon theme's coloured
        // variant is selected, then scale down smoothly for list/sidebar use.
        const int requestPixels = qMax(pixels, 64);
        image = icon.pixmap(QSize(requestPixels, requestPixels)).toImage();
        if (!image.isNull() && requestPixels != pixels) {
            image = image.scaled(pixels, pixels, Qt::KeepAspectRatio, Qt::SmoothTransformation);
        }
    }
    if (image.isNull()) {
        image = placeholder(pixels, iconName.left(1).toUpper());
    }
    if (size != nullptr) {
        *size = image.size();
    }
    return image;
}
