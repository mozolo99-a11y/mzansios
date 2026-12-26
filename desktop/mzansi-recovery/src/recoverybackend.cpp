#include "recoverybackend.hpp"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonValue>

namespace {
constexpr auto kService = "os.mzansi.Recovery";
constexpr auto kPath = "/os/mzansi/Recovery";
constexpr auto kInterface = "os.mzansi.Recovery1";
}

RecoveryBackend::RecoveryBackend(QObject *parent)
    : QObject(parent)
{
}

QJsonObject RecoveryBackend::callBlocking(const QString &method, const QVariantList &arguments, QString *error) const
{
    auto bus = QDBusConnection::systemBus();
    if (!bus.isConnected()) {
        if (error != nullptr) {
            *error = tr("The system bus is not available.");
        }
        return {};
    }
    QDBusMessage message = QDBusMessage::createMethodCall(
        QString::fromLatin1(kService), QString::fromLatin1(kPath),
        QString::fromLatin1(kInterface), method);
    message.setArguments(arguments);
    const QDBusMessage reply = bus.call(message, QDBus::Block, 8000);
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
            *error = tr("mzansi-recd returned an unreadable response.");
        }
        return {};
    }
    return document.object();
}

void RecoveryBackend::clearState(const QString &error)
{
    m_errorMessage = error;
    m_serviceAvailable = false;
    m_rootFilesystem.clear();
    m_snapshotsSupported = false;
    m_snapshotsDirMounted = false;
    m_snapshotReady = false;
    m_snapshotSupportDetail.clear();
    m_snapshotsDir.clear();
    m_snapshotCount = 0;
    m_backupAvailable = false;
    m_backupVersion.clear();
    m_backupDetail.clear();
    m_tarAvailable = false;
    m_diagnosticsDir.clear();
    m_diagnosticsDetail.clear();
    m_bootRepairAvailable = false;
    m_bootRepairReason.clear();
    m_usbAvailable = false;
    m_usbReason.clear();
    m_caveats.clear();
    m_snapshots.clear();
    m_history.clear();
    emit changed();
}

void RecoveryBackend::setError(const QString &error)
{
    m_errorMessage = error;
    emit changed();
}

void RecoveryBackend::parseStatus(const QJsonObject &status)
{
    m_rootFilesystem = status.value(QStringLiteral("root_filesystem")).toString();
    m_snapshotsSupported = status.value(QStringLiteral("snapshots_supported")).toBool();
    m_snapshotsDirMounted = status.value(QStringLiteral("snapshots_dir_separately_mounted")).toBool();
    m_snapshotReady = status.value(QStringLiteral("snapshot_ready")).toBool();
    m_snapshotSupportDetail = status.value(QStringLiteral("snapshot_support_detail")).toString();
    m_snapshotsDir = status.value(QStringLiteral("snapshots_dir")).toString();
    m_snapshotCount = status.value(QStringLiteral("snapshot_count")).toInt();
    const QJsonObject backup = status.value(QStringLiteral("backup")).toObject();
    m_backupAvailable = backup.value(QStringLiteral("available")).toBool();
    m_backupVersion = backup.value(QStringLiteral("version")).toString();
    m_backupDetail = backup.value(QStringLiteral("detail")).toString();
    const QJsonObject diagnostics = status.value(QStringLiteral("diagnostics")).toObject();
    m_tarAvailable = diagnostics.value(QStringLiteral("tar_available")).toBool();
    m_diagnosticsDir = diagnostics.value(QStringLiteral("directory")).toString();
    m_diagnosticsDetail = diagnostics.value(QStringLiteral("detail")).toString();
    const QJsonObject bootRepair = status.value(QStringLiteral("boot_repair")).toObject();
    m_bootRepairAvailable = bootRepair.value(QStringLiteral("available")).toBool();
    m_bootRepairReason = bootRepair.value(QStringLiteral("reason")).toString();
    const QJsonObject usb = status.value(QStringLiteral("recovery_usb")).toObject();
    m_usbAvailable = usb.value(QStringLiteral("available")).toBool();
    m_usbReason = usb.value(QStringLiteral("reason")).toString();
    m_caveats.clear();
    for (const QJsonValue &caveat : status.value(QStringLiteral("caveats")).toArray()) {
        m_caveats.append(caveat.toString());
    }
}

void RecoveryBackend::refresh()
{
    QString error;
    const QJsonObject status = callBlocking(QStringLiteral("Status"), {}, &error);
    if (!error.isEmpty() || status.isEmpty()) {
        clearState(error.isEmpty() ? tr("mzansi-recd did not return a status document.") : error);
        return;
    }
    m_serviceAvailable = true;
    parseStatus(status);
    error.clear();
    const QJsonObject snapshots = callBlocking(QStringLiteral("Snapshots"), {}, &error);
    if (error.isEmpty() && !snapshots.isEmpty()) {
        m_snapshots = snapshots.value(QStringLiteral("snapshots")).toArray().toVariantList();
    } else {
        m_snapshots.clear();
    }
    error.clear();
    const QJsonObject history = callBlocking(QStringLiteral("History"), {}, &error);
    if (error.isEmpty() && !history.isEmpty()) {
        const QVariantList entries = history.value(QStringLiteral("history")).toArray().toVariantList();
        m_history = entries.mid(0, 20);
    } else {
        m_history.clear();
    }
    m_errorMessage.clear();
    emit changed();
}

void RecoveryBackend::mutate(const QString &method, const QVariantList &arguments)
{
    if (m_busy) {
        return;
    }
    m_busy = true;
    m_errorMessage.clear();
    m_message = tr("Waiting for authorization and mzansi-recd...");
    emit changed();
    QDBusMessage message = QDBusMessage::createMethodCall(
        QString::fromLatin1(kService), QString::fromLatin1(kPath),
        QString::fromLatin1(kInterface), method);
    message.setArguments(arguments);
    auto *watcher = new QDBusPendingCallWatcher(
        QDBusConnection::systemBus().asyncCall(message, 3600000), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, method](QDBusPendingCallWatcher *call) {
        call->deleteLater();
        m_busy = false;
        const QDBusMessage reply = call->reply();
        if (reply.type() == QDBusMessage::ErrorMessage) {
            m_message.clear();
            m_errorMessage = reply.errorMessage();
            if (m_errorMessage.contains(QStringLiteral("AccessDenied"), Qt::CaseInsensitive)
                || m_errorMessage.contains(QStringLiteral("polkit"), Qt::CaseInsensitive)
                || m_errorMessage.contains(QStringLiteral("Not authorized"), Qt::CaseInsensitive)) {
                m_errorMessage = tr("Authorization was not granted by polkit: %1").arg(m_errorMessage);
            }
            emit changed();
            return;
        }
        const QJsonDocument document = QJsonDocument::fromJson(reply.arguments().value(0).toString().toUtf8());
        const QJsonObject payload = document.object();
        if (method == QStringLiteral("CreateSnapshot")) {
            m_message = tr("Created read-only snapshot %1").arg(payload.value(QStringLiteral("snapshot")).toObject().value(QStringLiteral("name")).toString());
        } else if (method == QStringLiteral("PruneSnapshot")) {
            m_message = tr("Deleted snapshot %1").arg(payload.value(QStringLiteral("deleted")).toString());
        } else if (method == QStringLiteral("CreateBackup")) {
            m_message = tr("Encrypted backup created (snapshot %1).").arg(payload.value(QStringLiteral("snapshot_id")).toString());
        } else if (method == QStringLiteral("RestoreBackup")) {
            m_message = tr("Backup restored into %1.").arg(payload.value(QStringLiteral("target")).toString());
        } else if (method == QStringLiteral("CreateDiagnostics")) {
            m_message = tr("Diagnostics bundle created at %1 (%2 bytes).")
                            .arg(payload.value(QStringLiteral("path")).toString())
                            .arg(payload.value(QStringLiteral("size_bytes")).toInteger());
        } else {
            m_message = tr("Operation completed.");
        }
        const QString successMessage = m_message;
        refresh();
        if (m_errorMessage.isEmpty()) {
            m_message = successMessage;
        }
        emit changed();
    });
}

void RecoveryBackend::createSnapshot(const QString &reason)
{
    mutate(QStringLiteral("CreateSnapshot"), {reason});
}

void RecoveryBackend::pruneSnapshot(const QString &name)
{
    mutate(QStringLiteral("PruneSnapshot"), {name});
}

void RecoveryBackend::createBackup(const QString &repository, const QString &pathsText, const QString &passphrase)
{
    QStringList paths;
    for (const QString &line : pathsText.split(QLatin1Char('\n'))) {
        for (const QString &part : line.split(QLatin1Char(':'))) {
            const QString trimmed = part.trimmed();
            if (!trimmed.isEmpty()) {
                paths.append(trimmed);
            }
        }
    }
    const QJsonArray array = QJsonArray::fromStringList(paths);
    const QString pathsJson = QString::fromUtf8(QJsonDocument(array).toJson(QJsonDocument::Compact));
    mutate(QStringLiteral("CreateBackup"), {pathsJson, repository, passphrase});
}

void RecoveryBackend::restoreBackup(const QString &repository, const QString &target, const QString &passphrase)
{
    mutate(QStringLiteral("RestoreBackup"), {repository, target, passphrase});
}

void RecoveryBackend::createDiagnostics()
{
    mutate(QStringLiteral("CreateDiagnostics"), {});
}
