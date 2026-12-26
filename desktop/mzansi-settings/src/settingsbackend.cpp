#include "settingsbackend.hpp"

#include <QDir>
#include <QDirIterator>
#include <QFile>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QProcess>
#include <QStandardPaths>
#include <QSysInfo>
#include <QTextStream>

namespace
{
QString currentUserName()
{
    QString login = QString::fromLocal8Bit(qgetenv("USER"));
    if (login.isEmpty()) {
        login = QDir::home().dirName();
    }
    return login;
}
} // namespace

SettingsBackend::SettingsBackend(QObject *parent)
    : QObject(parent)
{
    m_headerText = QStringLiteral("%1  ·  %2").arg(currentUserName(), QSysInfo::machineHostName());

    scanInstalledModules();
    loadAboutRows();

    QString catalogPath = QStringLiteral(":/data/catalog.json");
    if (!QFile::exists(catalogPath)) {
        const QString override = qEnvironmentVariable("MZANSI_SETTINGS_CATALOG");
        if (!override.isEmpty()) {
            catalogPath = override;
        }
    }
    QFile catalog(catalogPath);
    if (!catalog.open(QIODevice::ReadOnly)) {
        setError(tr("The settings catalog could not be loaded."));
        return;
    }
    const QByteArray json = catalog.readAll();
    if (json.isEmpty()) {
        setError(tr("The settings catalog is empty."));
        return;
    }
    loadCatalog(json);
}

QStringList SettingsBackend::applicationDirs()
{
    const QString override = qEnvironmentVariable("MZANSI_SETTINGS_APP_DIRS");
    if (!override.isEmpty()) {
        return override.split(QLatin1Char(':'), Qt::SkipEmptyParts);
    }
    return {
        QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + QStringLiteral("/applications"),
        QStringLiteral("/usr/local/share/applications"),
        QStringLiteral("/usr/share/applications"),
    };
}

QStringList SettingsBackend::splitCommandLine(const QString &line)
{
    return QProcess::splitCommand(line);
}

bool SettingsBackend::loadCatalog(const QByteArray &json, QString *error)
{
    QJsonParseError parseError;
    const QJsonDocument document = QJsonDocument::fromJson(json, &parseError);
    if (parseError.error != QJsonParseError::NoError || !document.isObject()) {
        const QString message = tr("The settings catalog is not valid JSON: %1").arg(parseError.errorString());
        if (error != nullptr) {
            *error = message;
        }
        setError(message);
        return false;
    }

    const QJsonObject root = document.object();
    QVariantList groups;
    for (const QJsonValue &value : root.value(QStringLiteral("groups")).toArray()) {
        const QJsonObject object = value.toObject();
        const QString id = object.value(QStringLiteral("id")).toString();
        const QString title = object.value(QStringLiteral("title")).toString();
        if (id.isEmpty() || title.isEmpty()) {
            const QString message = tr("A settings group is missing its id or title.");
            if (error != nullptr) {
                *error = message;
            }
            setError(message);
            return false;
        }
        QVariantMap group;
        group.insert(QStringLiteral("id"), id);
        group.insert(QStringLiteral("title"), title);
        groups.append(group);
    }

    QList<SettingsPage> pages;
    QStringList seenPageIds;
    const QJsonArray pageArray = root.value(QStringLiteral("pages")).toArray();
    for (const QJsonValue &value : pageArray) {
        const QJsonObject object = value.toObject();
        SettingsPage page;
        page.id = object.value(QStringLiteral("id")).toString();
        page.group = object.value(QStringLiteral("group")).toString();
        page.title = object.value(QStringLiteral("title")).toString();
        page.subtitle = object.value(QStringLiteral("subtitle")).toString();
        page.icon = object.value(QStringLiteral("icon")).toString();
        page.kind = object.value(QStringLiteral("kind")).toString(QStringLiteral("modules"));
        page.overview = object.value(QStringLiteral("overview")).toString();
        page.notice = object.value(QStringLiteral("notice")).toString();
        page.keywords = object.value(QStringLiteral("keywords")).toString();
        if (page.id.isEmpty() || page.title.isEmpty() || seenPageIds.contains(page.id)) {
            const QString message = tr("A settings page has a missing or duplicate id.");
            if (error != nullptr) {
                *error = message;
            }
            setError(message);
            return false;
        }
        seenPageIds.append(page.id);

        QStringList seenModuleIds;
        for (const QJsonValue &moduleValue : object.value(QStringLiteral("modules")).toArray()) {
            const QJsonObject moduleObject = moduleValue.toObject();
            SettingsModule module;
            module.id = moduleObject.value(QStringLiteral("id")).toString();
            module.title = moduleObject.value(QStringLiteral("title")).toString();
            module.description = moduleObject.value(QStringLiteral("description")).toString();
            module.keywords = moduleObject.value(QStringLiteral("keywords")).toString();
            if (module.id.isEmpty() || module.title.isEmpty() || seenModuleIds.contains(module.id)) {
                const QString message = tr("A settings module has a missing or duplicate id.");
                if (error != nullptr) {
                    *error = message;
                }
                setError(message);
                return false;
            }
            seenModuleIds.append(module.id);
            page.modules.append(module);
        }
        pages.append(page);
    }

    if (pages.isEmpty()) {
        const QString message = tr("The settings catalog does not contain any pages.");
        if (error != nullptr) {
            *error = message;
        }
        setError(message);
        return false;
    }

    m_pages = std::move(pages);
    m_groups = groups;
    clearError();
    emit catalogChanged();
    return true;
}

void SettingsBackend::scanInstalledModules()
{
    m_installed.clear();
    const QStringList directories = applicationDirs();
    for (const QString &directory : directories) {
        if (!QDir(directory).exists()) {
            continue;
        }
        QDirIterator iterator(directory, {QStringLiteral("kcm_*.desktop")}, QDir::Files);
        while (iterator.hasNext()) {
            const QString path = iterator.next();
            const QString id = QFileInfo(path).completeBaseName();
            if (m_installed.contains(id)) {
                continue; // a higher-priority directory already provided this module
            }
            QFile file(path);
            if (!file.open(QIODevice::ReadOnly | QIODevice::Text)) {
                continue;
            }
            QTextStream stream(&file);
            bool inEntry = false;
            QString execLine;
            while (!stream.atEnd()) {
                const QString line = stream.readLine().trimmed();
                if (line.startsWith(QLatin1Char('[')) && line.endsWith(QLatin1Char(']'))) {
                    inEntry = (line == QLatin1String("[Desktop Entry]"));
                    continue;
                }
                if (inEntry && line.startsWith(QLatin1String("Exec="))) {
                    execLine = line.mid(5).trimmed();
                    break;
                }
            }
            if (!execLine.isEmpty()) {
                m_installed.insert(id, execLine);
            }
        }
    }
}

QString SettingsBackend::resolvedProgram(const QString &program) const
{
    if (program.isEmpty()) {
        return {};
    }
    const QString base = QFileInfo(program).fileName();
    const QString override = qEnvironmentVariable("MZANSI_SETTINGS_SYSTEMSETTINGS");
    if (!override.isEmpty() && base == QLatin1String("systemsettings")) {
        const QFileInfo info(override);
        return (info.isFile() && info.isExecutable()) ? info.absoluteFilePath() : QString();
    }
    if (program.contains(QLatin1Char('/'))) {
        const QFileInfo info(program);
        return (info.isFile() && info.isExecutable()) ? info.absoluteFilePath() : QString();
    }
    return QStandardPaths::findExecutable(program);
}

QString SettingsBackend::moduleExec(const QString &moduleId) const
{
    return m_installed.value(moduleId);
}

bool SettingsBackend::moduleAvailable(const QString &moduleId) const
{
    const QStringList command = splitCommandLine(moduleExec(moduleId));
    if (command.isEmpty()) {
        return false;
    }
    return !resolvedProgram(command.constFirst()).isEmpty();
}

QStringList SettingsBackend::installedModuleIds() const
{
    QStringList ids = m_installed.keys();
    ids.sort();
    return ids;
}

const SettingsPage *SettingsBackend::findPage(const QString &id) const
{
    for (const SettingsPage &page : m_pages) {
        if (page.id == id) {
            return &page;
        }
    }
    return nullptr;
}

const SettingsModule *SettingsBackend::findModule(const QString &id) const
{
    for (const SettingsPage &page : m_pages) {
        for (const SettingsModule &module : page.modules) {
            if (module.id == id) {
                return &module;
            }
        }
    }
    return nullptr;
}

const QList<SettingsPage> &SettingsBackend::pageList() const
{
    return m_pages;
}

QVariantList SettingsBackend::groups() const
{
    return m_groups;
}

int SettingsBackend::totalModuleCount() const
{
    int count = 0;
    for (const SettingsPage &page : m_pages) {
        count += page.modules.size();
    }
    return count;
}

int SettingsBackend::availableModuleCount() const
{
    int count = 0;
    for (const SettingsPage &page : m_pages) {
        for (const SettingsModule &module : page.modules) {
            if (moduleAvailable(module.id)) {
                ++count;
            }
        }
    }
    return count;
}

QVariantList SettingsBackend::pages() const
{
    QVariantList list;
    list.reserve(m_pages.size());
    for (const SettingsPage &page : m_pages) {
        QVariantMap map;
        map.insert(QStringLiteral("id"), page.id);
        map.insert(QStringLiteral("group"), page.group);
        map.insert(QStringLiteral("title"), page.title);
        map.insert(QStringLiteral("subtitle"), page.subtitle);
        map.insert(QStringLiteral("icon"), page.icon);
        map.insert(QStringLiteral("kind"), page.kind);
        map.insert(QStringLiteral("overview"), page.overview);
        map.insert(QStringLiteral("notice"), page.notice);
        map.insert(QStringLiteral("keywords"), page.keywords);
        QVariantList modules;
        modules.reserve(page.modules.size());
        for (const SettingsModule &module : page.modules) {
            QVariantMap moduleMap;
            moduleMap.insert(QStringLiteral("id"), module.id);
            moduleMap.insert(QStringLiteral("title"), module.title);
            moduleMap.insert(QStringLiteral("description"), module.description);
            moduleMap.insert(QStringLiteral("keywords"), module.keywords);
            moduleMap.insert(QStringLiteral("available"), moduleAvailable(module.id));
            modules.append(moduleMap);
        }
        map.insert(QStringLiteral("modules"), modules);
        list.append(map);
    }
    return list;
}

QVariantList SettingsBackend::aboutRows() const
{
    return m_aboutRows;
}

QString SettingsBackend::headerText() const
{
    return m_headerText;
}

QString SettingsBackend::errorMessage() const
{
    return m_errorMessage;
}

void SettingsBackend::setError(const QString &message)
{
    if (m_errorMessage == message) {
        return;
    }
    m_errorMessage = message;
    emit errorMessageChanged();
}

void SettingsBackend::clearError()
{
    setError(QString());
}

QVariantMap SettingsBackend::parseOsRelease(const QString &text)
{
    QVariantMap values;
    const QStringList lines = text.split(QLatin1Char('\n'));
    for (const QString &raw : lines) {
        const QString line = raw.trimmed();
        if (line.isEmpty() || line.startsWith(QLatin1Char('#'))) {
            continue;
        }
        const int equals = line.indexOf(QLatin1Char('='));
        if (equals <= 0) {
            continue;
        }
        const QString key = line.left(equals).trimmed();
        QString value = line.mid(equals + 1).trimmed();
        if (value.size() >= 2
            && ((value.startsWith(QLatin1Char('"')) && value.endsWith(QLatin1Char('"')))
                || (value.startsWith(QLatin1Char('\'')) && value.endsWith(QLatin1Char('\''))))) {
            value = value.mid(1, value.size() - 2);
        }
        values.insert(key, value);
    }
    return values;
}

QString SettingsBackend::packageVersion(const QString &package)
{
    const QString statusPath = qEnvironmentVariable(
        "MZANSI_SETTINGS_DPKG_STATUS", QStringLiteral("/var/lib/dpkg/status"));
    QFile file(statusPath);
    if (!file.open(QIODevice::ReadOnly | QIODevice::Text)) {
        return {};
    }
    QTextStream stream(&file);
    bool wanted = false;
    while (!stream.atEnd()) {
        const QString line = stream.readLine();
        if (line.isEmpty()) {
            wanted = false;
            continue;
        }
        if (line.startsWith(QLatin1String("Package: "))) {
            wanted = (line.mid(9).trimmed() == package);
            continue;
        }
        if (wanted && line.startsWith(QLatin1String("Version: "))) {
            QString version = line.mid(9).trimmed();
            const int epoch = version.indexOf(QLatin1Char(':'));
            if (epoch >= 0) {
                version = version.mid(epoch + 1);
            }
            const int revision = version.indexOf(QLatin1Char('-'));
            if (revision >= 0) {
                version = version.left(revision);
            }
            return version;
        }
    }
    return {};
}

void SettingsBackend::loadAboutRows()
{
    m_aboutRows.clear();

    const QString override = qEnvironmentVariable("MZANSI_SETTINGS_OS_RELEASE");
    QString osPath = override.isEmpty() ? QStringLiteral("/etc/os-release") : override;
    if (!QFileInfo::exists(osPath)) {
        osPath = QStringLiteral("/usr/lib/os-release");
    }
    QVariantMap os;
    QFile file(osPath);
    if (file.open(QIODevice::ReadOnly | QIODevice::Text)) {
        os = parseOsRelease(QString::fromUtf8(file.readAll()));
    }

    const auto addRow = [this](const QString &label, const QString &value) {
        if (value.trimmed().isEmpty()) {
            return;
        }
        QVariantMap row;
        row.insert(QStringLiteral("label"), label);
        row.insert(QStringLiteral("value"), value.trimmed());
        m_aboutRows.append(row);
    };

    QString prettyName = os.value(QStringLiteral("PRETTY_NAME")).toString();
    if (prettyName.isEmpty()) {
        prettyName = QStringLiteral("Mzansi OS");
    }
    addRow(tr("Operating system"), prettyName);
    addRow(tr("Version"), os.value(QStringLiteral("VERSION")).toString());
    addRow(tr("Kernel"), QStringLiteral("%1 %2").arg(QSysInfo::kernelType(), QSysInfo::kernelVersion()));
    addRow(tr("Architecture"), QSysInfo::currentCpuArchitecture());

    const QString plasma = packageVersion(QStringLiteral("plasma-workspace"));
    if (!plasma.isEmpty()) {
        addRow(tr("KDE Plasma"), plasma);
    }

    QString session = qEnvironmentVariable("XDG_SESSION_TYPE");
    const QString desktop = qEnvironmentVariable("XDG_CURRENT_DESKTOP");
    if (!desktop.isEmpty()) {
        session = session.isEmpty() ? desktop : QStringLiteral("%1 · %2").arg(session, desktop);
    }
    addRow(tr("Session"), session);
    addRow(tr("Host name"), QSysInfo::machineHostName());
    addRow(tr("User"), currentUserName());
}

bool SettingsBackend::launchProgram(const QString &program, const QStringList &arguments)
{
    // Detach with stdio bound to /dev/null so a launched settings window cannot
    // inherit pipes from a launcher process and die from SIGPIPE later.
    QProcess process;
    process.setProgram(program);
    process.setArguments(arguments);
    process.setWorkingDirectory(QDir::homePath());
    process.setStandardInputFile(QProcess::nullDevice());
    process.setStandardOutputFile(QProcess::nullDevice());
    process.setStandardErrorFile(QProcess::nullDevice());
    qint64 pid = 0;
    return process.startDetached(&pid);
}

bool SettingsBackend::openModule(const QString &moduleId)
{
    const SettingsModule *module = findModule(moduleId);
    if (module == nullptr) {
        setError(tr("Unknown settings module: %1").arg(moduleId));
        return false;
    }
    QStringList arguments = splitCommandLine(moduleExec(moduleId));
    if (arguments.isEmpty()) {
        setError(tr("“%1” is not installed on this system.").arg(module->title));
        return false;
    }
    const QString program = resolvedProgram(arguments.takeFirst());
    if (program.isEmpty()) {
        setError(tr("The settings host for “%1” is not installed.").arg(module->title));
        return false;
    }
    if (!launchProgram(program, arguments)) {
        setError(tr("Could not start “%1”.").arg(module->title));
        return false;
    }
    clearError();
    return true;
}

bool SettingsBackend::openPage(const QString &pageId)
{
    const SettingsPage *page = findPage(pageId);
    if (page == nullptr) {
        setError(tr("Unknown settings page: %1").arg(pageId));
        return false;
    }
    for (const SettingsModule &module : page->modules) {
        if (moduleAvailable(module.id)) {
            return openModule(module.id);
        }
    }
    if (page->kind == QLatin1String("about")) {
        return openSystemSettings();
    }
    setError(tr("No settings modules are installed for “%1”.").arg(page->title));
    return false;
}

bool SettingsBackend::openSystemSettings()
{
    const QString program = resolvedProgram(QStringLiteral("systemsettings"));
    if (program.isEmpty()) {
        setError(tr("KDE System Settings is not installed."));
        return false;
    }
    if (!launchProgram(program, {})) {
        setError(tr("Could not start KDE System Settings."));
        return false;
    }
    clearError();
    return true;
}

void SettingsBackend::refresh()
{
    scanInstalledModules();
    loadAboutRows();
    emit catalogChanged();
}
