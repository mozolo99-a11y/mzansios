#include "installerbackend.hpp"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusReply>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonValue>

namespace {
constexpr auto kService = "os.mzansi.Apps";
constexpr auto kPath = "/os/mzansi/Apps";
constexpr auto kInterface = "os.mzansi.Apps1";
}

InstallerBackend::InstallerBackend(QObject *parent)
    : QObject(parent)
{
    m_pollTimer.setInterval(250);
    connect(&m_pollTimer, &QTimer::timeout, this, &InstallerBackend::pollJob);
}

bool InstallerBackend::canInstall() const
{
    return m_state == QStringLiteral("review")
        && m_supportedKind
        && m_runtimeAvailable
        && m_architectureSupported
        && (!m_requiresConsent || m_allowUnsigned);
}

QJsonObject InstallerBackend::call(const QString &method, const QVariantList &arguments, QString *error) const
{
    auto bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) {
        if (error != nullptr) {
            *error = tr("The desktop session bus is not available.");
        }
        return {};
    }
    QDBusMessage message = QDBusMessage::createMethodCall(
        QString::fromLatin1(kService), QString::fromLatin1(kPath),
        QString::fromLatin1(kInterface), method);
    message.setArguments(arguments);
    const QDBusMessage reply = bus.call(message, QDBus::Block, 30000);
    if (reply.type() == QDBusMessage::ErrorMessage) {
        if (error != nullptr) {
            *error = reply.errorMessage();
        }
        return {};
    }
    const QVariantList values = reply.arguments();
    if (values.isEmpty()) {
        return {};
    }
    const QByteArray payload = values.constFirst().toString().toUtf8();
    QJsonParseError parseError{};
    const QJsonDocument document = QJsonDocument::fromJson(payload, &parseError);
    if (parseError.error != QJsonParseError::NoError || !document.isObject()) {
        if (error != nullptr) {
            *error = tr("mzansi-appd returned an unreadable response.");
        }
        return {};
    }
    return document.object();
}

void InstallerBackend::resetReport()
{
    m_kind.clear();
    m_architecture.clear();
    m_installerHint.clear();
    m_sha256.clear();
    m_signatureState.clear();
    m_requiresConsent = true;
    m_consentReason.clear();
    m_compatibilityStatus = QStringLiteral("untested");
    m_compatibilityRating.clear();
    m_runtimeId.clear();
    m_runtimeAvailable = false;
    m_architectureSupported = false;
    m_supportedKind = false;
    m_publisher.clear();
    m_productName.clear();
    m_notes.clear();
    m_allowUnsigned = false;
    m_errorMessage.clear();
    m_errorDetail.clear();
    m_logTail.clear();
    m_installedAppId.clear();
    m_installedName.clear();
    m_notice.clear();
    m_jobId.clear();
    m_progress = 0;
    m_phase.clear();
}

void InstallerBackend::finishWithError(const QString &summary, const QString &detail, const QString &log)
{
    m_pollTimer.stop();
    m_state = QStringLiteral("error");
    m_errorMessage = summary;
    m_errorDetail = detail;
    if (!log.isEmpty()) {
        m_logTail = log;
    }
    emit changed();
}

void InstallerBackend::setAllowUnsigned(bool value)
{
    if (m_allowUnsigned == value) {
        return;
    }
    m_allowUnsigned = value;
    emit changed();
}

void InstallerBackend::setNetwork(bool value)
{
    if (m_network == value) {
        return;
    }
    m_network = value;
    emit changed();
}

void InstallerBackend::setDesktopShortcut(bool value)
{
    if (m_desktopShortcut == value) {
        return;
    }
    m_desktopShortcut = value;
    emit changed();
}

void InstallerBackend::inspect(const QString &path)
{
    m_pollTimer.stop();
    resetReport();
    m_filePath = path;
    m_fileName = QFileInfo(path).fileName();
    if (path.isEmpty()) {
        m_state = QStringLiteral("empty");
        emit changed();
        return;
    }
    QString error;
    const QJsonObject report = call(QStringLiteral("Inspect"), {path}, &error);
    if (!error.isEmpty()) {
        m_state = QStringLiteral("inspectFailed");
        m_errorMessage = tr("The installer could not be inspected");
        m_errorDetail = error;
        emit changed();
        return;
    }
    m_kind = report.value(QStringLiteral("kind")).toString();
    m_architecture = report.value(QStringLiteral("architecture")).toString();
    m_installerHint = report.value(QStringLiteral("installer_hint")).toString();
    m_sha256 = report.value(QStringLiteral("sha256")).toString();
    const QJsonObject signature = report.value(QStringLiteral("signature")).toObject();
    m_signatureState = signature.value(QStringLiteral("state")).toString();
    m_requiresConsent = report.value(QStringLiteral("requires_consent")).toBool(true);
    m_consentReason = report.value(QStringLiteral("consent_reason")).toString();
    const QJsonObject runtime = report.value(QStringLiteral("runtime")).toObject();
    m_runtimeId = runtime.value(QStringLiteral("id")).toString();
    m_runtimeAvailable = runtime.value(QStringLiteral("available")).toBool(false);
    m_architectureSupported = report.value(QStringLiteral("architecture_supported")).toBool(false);
    const QJsonObject compatibility = report.value(QStringLiteral("compatibility")).toObject();
    m_compatibilityStatus = compatibility.value(QStringLiteral("status")).toString(QStringLiteral("untested"));
    m_compatibilityRating = compatibility.value(QStringLiteral("rating")).toString();
    const QJsonObject metadata = report.value(QStringLiteral("metadata")).toObject();
    m_publisher = metadata.value(QStringLiteral("summary")).toObject().value(QStringLiteral("author")).toString();
    m_productName = metadata.value(QStringLiteral("product_name")).toString();
    for (const QJsonValue &note : report.value(QStringLiteral("notes")).toArray()) {
        m_notes.append(note.toString());
    }
    m_supportedKind = (m_kind == QStringLiteral("exe") || m_kind == QStringLiteral("msi")) && m_architectureSupported;
    m_state = m_supportedKind ? QStringLiteral("review") : QStringLiteral("inspectFailed");
    if (!m_supportedKind) {
        m_errorMessage = tr("This file cannot be installed");
        if (m_kind != QStringLiteral("exe") && m_kind != QStringLiteral("msi")) {
            m_errorDetail = tr("The file is not a valid Windows EXE or MSI installer.");
        } else if (!m_architectureSupported) {
            m_errorDetail = tr("The installer targets %1, which this computer cannot run with the installed Wine runtime.").arg(m_architecture);
        } else {
            m_errorDetail = tr("This installer type is not supported.");
        }
    }
    emit changed();
}

void InstallerBackend::install()
{
    if (!canInstall()) {
        return;
    }
    QJsonArray arguments;
    for (const QString &argument : m_installerArguments) {
        arguments.append(argument);
    }
    const QJsonObject options{
        {QStringLiteral("allow_unsigned"), m_allowUnsigned},
        {QStringLiteral("network"), m_network},
        {QStringLiteral("desktop_shortcut"), m_desktopShortcut},
        {QStringLiteral("installer_args"), arguments},
    };
    const QString optionsJson = QString::fromUtf8(QJsonDocument(options).toJson(QJsonDocument::Compact));
    QString error;
    QDBusMessage message = QDBusMessage::createMethodCall(
        QString::fromLatin1(kService), QString::fromLatin1(kPath),
        QString::fromLatin1(kInterface), QStringLiteral("Install"));
    message.setArguments({m_filePath, optionsJson});
    const QDBusMessage reply = QDBusConnection::sessionBus().call(message, QDBus::Block, 30000);
    if (reply.type() == QDBusMessage::ErrorMessage || reply.arguments().isEmpty()) {
        finishWithError(tr("The installation could not be started"), reply.errorMessage());
        return;
    }
    m_jobId = reply.arguments().constFirst().toString();
    m_progress = 0;
    m_phase = tr("queued");
    m_state = QStringLiteral("installing");
    m_pollFailures = 0;
    m_errorMessage.clear();
    m_errorDetail.clear();
    m_logTail.clear();
    m_pollTimer.start();
    emit changed();
}

void InstallerBackend::cancel()
{
    if (m_jobId.isEmpty() || m_state != QStringLiteral("installing")) {
        return;
    }
    QString error;
    QDBusMessage message = QDBusMessage::createMethodCall(
        QString::fromLatin1(kService), QString::fromLatin1(kPath),
        QString::fromLatin1(kInterface), QStringLiteral("Cancel"));
    message.setArguments({m_jobId});
    QDBusConnection::sessionBus().call(message, QDBus::Block, 5000);
    m_phase = tr("cancelling - stopping the sandbox");
    emit changed();
}

void InstallerBackend::pollJob()
{
    if (m_jobId.isEmpty()) {
        m_pollTimer.stop();
        return;
    }
    QString error;
    const QJsonObject job = call(QStringLiteral("JobStatus"), {m_jobId}, &error);
    if (!error.isEmpty()) {
        ++m_pollFailures;
        if (m_pollFailures >= 8) {
            finishWithError(tr("Lost contact with mzansi-appd"), error, m_logTail);
        }
        return;
    }
    m_pollFailures = 0;
    m_progress = job.value(QStringLiteral("progress")).toInt();
    m_phase = job.value(QStringLiteral("phase")).toString();
    m_logTail = job.value(QStringLiteral("log_tail")).toString();
    const QString jobState = job.value(QStringLiteral("state")).toString();
    if (jobState == QStringLiteral("succeeded")) {
        m_pollTimer.stop();
        m_progress = 100;
        m_installedAppId = job.value(QStringLiteral("app_id")).toString();
        if (m_installedAppId.isEmpty()) {
            m_installedAppId = job.value(QStringLiteral("summary")).toString().section(QLatin1Char('('), 1).section(QLatin1Char(')'), 0, 0);
        }
        m_installedName = m_productName.isEmpty() ? QFileInfo(m_fileName).completeBaseName() : m_productName;
        QString appError;
        const QJsonObject app = call(QStringLiteral("App"), {m_installedAppId}, &appError);
        if (appError.isEmpty() && !app.value(QStringLiteral("display_name")).toString().isEmpty()) {
            m_installedName = app.value(QStringLiteral("display_name")).toString();
        }
        m_state = QStringLiteral("success");
        m_notice = tr("The application is now available in Mzansi Start and in Mzansi Explorer.");
        emit changed();
        return;
    }
    if (jobState == QStringLiteral("failed")) {
        finishWithError(job.value(QStringLiteral("summary")).toString(tr("Installation failed")),
                        job.value(QStringLiteral("detail")).toString(),
                        m_logTail);
        return;
    }
    if (jobState == QStringLiteral("cancelled")) {
        m_pollTimer.stop();
        m_state = QStringLiteral("cancelled");
        m_notice = job.value(QStringLiteral("detail")).toString(tr("The installation was cancelled. No application was registered and the temporary prefix was removed."));
        emit changed();
        return;
    }
    emit changed();
}

void InstallerBackend::backToReview()
{
    m_pollTimer.stop();
    if (m_supportedKind) {
        m_state = QStringLiteral("review");
        m_errorMessage.clear();
        m_errorDetail.clear();
        m_logTail.clear();
        m_jobId.clear();
        m_progress = 0;
        m_phase.clear();
    } else {
        m_state = QStringLiteral("empty");
    }
    emit changed();
}

void InstallerBackend::launchInstalled()
{
    if (m_installedAppId.isEmpty()) {
        return;
    }
    QString error;
    QDBusMessage message = QDBusMessage::createMethodCall(
        QString::fromLatin1(kService), QString::fromLatin1(kPath),
        QString::fromLatin1(kInterface), QStringLiteral("Launch"));
    message.setArguments({m_installedAppId, QString()});
    const QDBusMessage reply = QDBusConnection::sessionBus().call(message, QDBus::Block, 10000);
    if (reply.type() == QDBusMessage::ErrorMessage) {
        m_notice = tr("The launch request failed: %1").arg(reply.errorMessage());
    } else {
        m_notice = tr("Launch requested. The application runs in its isolated prefix.");
    }
    emit changed();
}
