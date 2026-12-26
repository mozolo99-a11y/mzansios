#pragma once

#include <QJsonObject>
#include <QObject>
#include <QString>
#include <QStringList>
#include <QTimer>

class InstallerBackend : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString state READ state NOTIFY changed)
    Q_PROPERTY(QString filePath READ filePath NOTIFY changed)
    Q_PROPERTY(QString fileName READ fileName NOTIFY changed)
    Q_PROPERTY(QString kind READ kind NOTIFY changed)
    Q_PROPERTY(QString architecture READ architecture NOTIFY changed)
    Q_PROPERTY(QString installerHint READ installerHint NOTIFY changed)
    Q_PROPERTY(QString sha256 READ sha256 NOTIFY changed)
    Q_PROPERTY(QString signatureState READ signatureState NOTIFY changed)
    Q_PROPERTY(bool requiresConsent READ requiresConsent NOTIFY changed)
    Q_PROPERTY(QString consentReason READ consentReason NOTIFY changed)
    Q_PROPERTY(QString compatibilityStatus READ compatibilityStatus NOTIFY changed)
    Q_PROPERTY(QString compatibilityRating READ compatibilityRating NOTIFY changed)
    Q_PROPERTY(QString runtimeId READ runtimeId NOTIFY changed)
    Q_PROPERTY(bool runtimeAvailable READ runtimeAvailable NOTIFY changed)
    Q_PROPERTY(bool architectureSupported READ architectureSupported NOTIFY changed)
    Q_PROPERTY(QString publisher READ publisher NOTIFY changed)
    Q_PROPERTY(QString productName READ productName NOTIFY changed)
    Q_PROPERTY(QStringList notes READ notes NOTIFY changed)
    Q_PROPERTY(bool allowUnsigned READ allowUnsigned WRITE setAllowUnsigned NOTIFY changed)
    Q_PROPERTY(bool network READ network WRITE setNetwork NOTIFY changed)
    Q_PROPERTY(bool desktopShortcut READ desktopShortcut WRITE setDesktopShortcut NOTIFY changed)
    Q_PROPERTY(QString jobId READ jobId NOTIFY changed)
    Q_PROPERTY(int progress READ progress NOTIFY changed)
    Q_PROPERTY(QString phase READ phase NOTIFY changed)
    Q_PROPERTY(QString errorMessage READ errorMessage NOTIFY changed)
    Q_PROPERTY(QString errorDetail READ errorDetail NOTIFY changed)
    Q_PROPERTY(QString logTail READ logTail NOTIFY changed)
    Q_PROPERTY(QString installedAppId READ installedAppId NOTIFY changed)
    Q_PROPERTY(QString installedName READ installedName NOTIFY changed)
    Q_PROPERTY(QString notice READ notice NOTIFY changed)
    Q_PROPERTY(bool canInstall READ canInstall NOTIFY changed)

public:
    explicit InstallerBackend(QObject *parent = nullptr);

    QString state() const { return m_state; }
    QString filePath() const { return m_filePath; }
    QString fileName() const { return m_fileName; }
    QString kind() const { return m_kind; }
    QString architecture() const { return m_architecture; }
    QString installerHint() const { return m_installerHint; }
    QString sha256() const { return m_sha256; }
    QString signatureState() const { return m_signatureState; }
    bool requiresConsent() const { return m_requiresConsent; }
    QString consentReason() const { return m_consentReason; }
    QString compatibilityStatus() const { return m_compatibilityStatus; }
    QString compatibilityRating() const { return m_compatibilityRating; }
    QString runtimeId() const { return m_runtimeId; }
    bool runtimeAvailable() const { return m_runtimeAvailable; }
    bool architectureSupported() const { return m_architectureSupported; }
    QString publisher() const { return m_publisher; }
    QString productName() const { return m_productName; }
    QStringList notes() const { return m_notes; }
    bool allowUnsigned() const { return m_allowUnsigned; }
    bool network() const { return m_network; }
    bool desktopShortcut() const { return m_desktopShortcut; }
    QString jobId() const { return m_jobId; }
    int progress() const { return m_progress; }
    QString phase() const { return m_phase; }
    QString errorMessage() const { return m_errorMessage; }
    QString errorDetail() const { return m_errorDetail; }
    QString logTail() const { return m_logTail; }
    QString installedAppId() const { return m_installedAppId; }
    QString installedName() const { return m_installedName; }
    QString notice() const { return m_notice; }
    bool canInstall() const;

    void setAllowUnsigned(bool value);
    void setNetwork(bool value);
    void setDesktopShortcut(bool value);
    void setInstallerArguments(const QStringList &arguments) { m_installerArguments = arguments; }

    Q_INVOKABLE void inspect(const QString &path);
    Q_INVOKABLE void install();
    Q_INVOKABLE void cancel();
    Q_INVOKABLE void backToReview();
    Q_INVOKABLE void launchInstalled();

signals:
    void changed();

private slots:
    void pollJob();

private:
    QJsonObject call(const QString &method, const QVariantList &arguments, QString *error) const;
    void resetReport();
    void finishWithError(const QString &summary, const QString &detail, const QString &log = QString());

    QString m_state = QStringLiteral("empty");
    QString m_filePath;
    QString m_fileName;
    QString m_kind;
    QString m_architecture;
    QString m_installerHint;
    QString m_sha256;
    QString m_signatureState;
    bool m_requiresConsent = true;
    QString m_consentReason;
    QString m_compatibilityStatus = QStringLiteral("untested");
    QString m_compatibilityRating;
    QString m_runtimeId;
    bool m_runtimeAvailable = false;
    bool m_architectureSupported = false;
    bool m_supportedKind = false;
    QString m_publisher;
    QString m_productName;
    QStringList m_notes;
    bool m_allowUnsigned = false;
    bool m_network = false;
    bool m_desktopShortcut = false;
    QString m_jobId;
    int m_progress = 0;
    QString m_phase;
    QString m_errorMessage;
    QString m_errorDetail;
    QString m_logTail;
    QString m_installedAppId;
    QString m_installedName;
    QString m_notice;
    QStringList m_installerArguments;
    QTimer m_pollTimer;
    int m_pollFailures = 0;
};
