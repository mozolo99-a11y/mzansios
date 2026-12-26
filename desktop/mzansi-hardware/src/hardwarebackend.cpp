#include "hardwarebackend.hpp"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QJsonDocument>
#include <QJsonArray>

namespace {
QVariantMap defaultInventory()
{
    return {
        {QStringLiteral("system"), QVariantMap{}},
        {QStringLiteral("cpu"), QVariantMap{}},
        {QStringLiteral("memory"), QVariantMap{}},
        {QStringLiteral("storage"), QVariantList{}},
        {QStringLiteral("network"), QVariantList{}},
        {QStringLiteral("usb"), QVariantList{}},
        {QStringLiteral("gpus"), QVariantList{}},
        {QStringLiteral("audio"), QVariantList{}},
        {QStringLiteral("displays"), QVariantList{}},
        {QStringLiteral("bluetooth"), QVariantMap{{QStringLiteral("adapters"), QVariantList{}}}},
        {QStringLiteral("printers"), QVariantList{}},
        {QStringLiteral("firmware"), QVariantMap{}},
    };
}
}

HardwareBackend::HardwareBackend(QObject *parent)
    : QObject(parent)
    , m_inventory(defaultInventory())
{
}

QJsonObject HardwareBackend::call(const QString &method, QString *error) const
{
    auto bus = QDBusConnection::systemBus();
    if (!bus.isConnected()) {
        if (error != nullptr) {
            *error = tr("The system bus is not available.");
        }
        return {};
    }
    QDBusMessage message = QDBusMessage::createMethodCall(
        QStringLiteral("os.mzansi.Hardware"), QStringLiteral("/os/mzansi/Hardware"),
        QStringLiteral("os.mzansi.Hardware1"), method);
    const QDBusMessage reply = bus.call(message, QDBus::Block, 15000);
    if (reply.type() == QDBusMessage::ErrorMessage) {
        if (error != nullptr) {
            *error = reply.errorMessage();
        }
        return {};
    }
    if (reply.arguments().isEmpty()) {
        return {};
    }
    const QJsonDocument document = QJsonDocument::fromJson(reply.arguments().constFirst().toString().toUtf8());
    if (!document.isObject()) {
        if (error != nullptr) {
            *error = tr("mzansi-hwd returned an unreadable response.");
        }
        return {};
    }
    return document.object();
}

void HardwareBackend::refresh()
{
    m_loading = true;
    m_errorMessage.clear();
    emit changed();
    QString error;
    const QJsonObject inventory = call(QStringLiteral("Inventory"), &error);
    if (error.isEmpty() && !inventory.isEmpty()) {
        m_inventory = inventory.toVariantMap();
        m_available = true;
    } else {
        m_inventory = defaultInventory();
        m_profile.clear();
        m_firmware.clear();
        m_available = false;
        m_errorMessage = error.isEmpty() ? tr("mzansi-hwd returned no inventory.") : error;
        m_loading = false;
        emit changed();
        return;
    }
    const QJsonObject profile = call(QStringLiteral("Profile"), &error);
    if (error.isEmpty()) {
        m_profile = profile.toVariantMap();
    }
    error.clear();
    const QJsonObject firmware = call(QStringLiteral("FirmwareUpdates"), &error);
    if (error.isEmpty()) {
        m_firmware = firmware.toVariantMap();
    }
    if (!error.isEmpty()) {
        m_errorMessage = tr("Firmware delegation could not be queried: %1").arg(error);
    }
    m_loading = false;
    emit changed();
}
