#pragma once

#include <QJsonObject>
#include <QObject>
#include <QString>
#include <QStringList>
#include <QVariantList>

class RecoveryBackend : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool busy READ busy NOTIFY changed)
    Q_PROPERTY(QString message READ message NOTIFY changed)
    Q_PROPERTY(QString errorMessage READ errorMessage NOTIFY changed)
    Q_PROPERTY(QString rootFilesystem READ rootFilesystem NOTIFY changed)
    Q_PROPERTY(bool snapshotsSupported READ snapshotsSupported NOTIFY changed)
    Q_PROPERTY(bool snapshotsDirMounted READ snapshotsDirMounted NOTIFY changed)
    Q_PROPERTY(bool snapshotReady READ snapshotReady NOTIFY changed)
    Q_PROPERTY(QString snapshotSupportDetail READ snapshotSupportDetail NOTIFY changed)
    Q_PROPERTY(QString snapshotsDir READ snapshotsDir NOTIFY changed)
    Q_PROPERTY(int snapshotCount READ snapshotCount NOTIFY changed)
    Q_PROPERTY(bool backupAvailable READ backupAvailable NOTIFY changed)
    Q_PROPERTY(QString backupVersion READ backupVersion NOTIFY changed)
    Q_PROPERTY(QString backupDetail READ backupDetail NOTIFY changed)
    Q_PROPERTY(bool tarAvailable READ tarAvailable NOTIFY changed)
    Q_PROPERTY(QString diagnosticsDir READ diagnosticsDir NOTIFY changed)
    Q_PROPERTY(QString diagnosticsDetail READ diagnosticsDetail NOTIFY changed)
    Q_PROPERTY(bool bootRepairAvailable READ bootRepairAvailable NOTIFY changed)
    Q_PROPERTY(QString bootRepairReason READ bootRepairReason NOTIFY changed)
    Q_PROPERTY(bool usbAvailable READ usbAvailable NOTIFY changed)
    Q_PROPERTY(QString usbReason READ usbReason NOTIFY changed)
    Q_PROPERTY(QStringList caveats READ caveats NOTIFY changed)
    Q_PROPERTY(QVariantList snapshots READ snapshots NOTIFY changed)
    Q_PROPERTY(QVariantList history READ history NOTIFY changed)
    Q_PROPERTY(bool serviceAvailable READ serviceAvailable NOTIFY changed)

public:
    explicit RecoveryBackend(QObject *parent = nullptr);

    bool busy() const { return m_busy; }
    QString message() const { return m_message; }
    QString errorMessage() const { return m_errorMessage; }
    QString rootFilesystem() const { return m_rootFilesystem; }
    bool snapshotsSupported() const { return m_snapshotsSupported; }
    bool snapshotsDirMounted() const { return m_snapshotsDirMounted; }
    bool snapshotReady() const { return m_snapshotReady; }
    QString snapshotSupportDetail() const { return m_snapshotSupportDetail; }
    QString snapshotsDir() const { return m_snapshotsDir; }
    int snapshotCount() const { return m_snapshotCount; }
    bool backupAvailable() const { return m_backupAvailable; }
    QString backupVersion() const { return m_backupVersion; }
    QString backupDetail() const { return m_backupDetail; }
    bool tarAvailable() const { return m_tarAvailable; }
    QString diagnosticsDir() const { return m_diagnosticsDir; }
    QString diagnosticsDetail() const { return m_diagnosticsDetail; }
    bool bootRepairAvailable() const { return m_bootRepairAvailable; }
    QString bootRepairReason() const { return m_bootRepairReason; }
    bool usbAvailable() const { return m_usbAvailable; }
    QString usbReason() const { return m_usbReason; }
    QStringList caveats() const { return m_caveats; }
    QVariantList snapshots() const { return m_snapshots; }
    QVariantList history() const { return m_history; }
    bool serviceAvailable() const { return m_serviceAvailable; }

    Q_INVOKABLE void refresh();
    Q_INVOKABLE void createSnapshot(const QString &reason);
    Q_INVOKABLE void pruneSnapshot(const QString &name);
    Q_INVOKABLE void createBackup(const QString &repository, const QString &pathsText, const QString &passphrase);
    Q_INVOKABLE void restoreBackup(const QString &repository, const QString &target, const QString &passphrase);
    Q_INVOKABLE void createDiagnostics();

signals:
    void changed();

private:
    QJsonObject callBlocking(const QString &method, const QVariantList &arguments, QString *error) const;
    void mutate(const QString &method, const QVariantList &arguments);
    void parseStatus(const QJsonObject &status);
    void setError(const QString &error);
    void clearState(const QString &error);

    bool m_busy = false;
    QString m_message;
    QString m_errorMessage;
    QString m_rootFilesystem;
    bool m_snapshotsSupported = false;
    bool m_snapshotsDirMounted = false;
    bool m_snapshotReady = false;
    QString m_snapshotSupportDetail;
    QString m_snapshotsDir;
    int m_snapshotCount = 0;
    bool m_backupAvailable = false;
    QString m_backupVersion;
    QString m_backupDetail;
    bool m_tarAvailable = false;
    QString m_diagnosticsDir;
    QString m_diagnosticsDetail;
    bool m_bootRepairAvailable = false;
    QString m_bootRepairReason;
    bool m_usbAvailable = false;
    QString m_usbReason;
    QStringList m_caveats;
    QVariantList m_snapshots;
    QVariantList m_history;
    bool m_serviceAvailable = false;
};
