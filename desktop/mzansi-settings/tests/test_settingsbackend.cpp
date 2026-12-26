#include "settingsbackend.hpp"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QMap>
#include <QSet>
#include <QSignalSpy>
#include <QStandardPaths>
#include <QTemporaryDir>
#include <QTest>

namespace
{
QString writeFile(const QString &path, const QByteArray &contents, bool executable = false)
{
    QDir().mkpath(QFileInfo(path).absolutePath());
    QFile file(path);
    if (!file.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        return {};
    }
    file.write(contents);
    file.close();
    if (executable) {
        QFile::setPermissions(path, QFileDevice::ReadOwner | QFileDevice::WriteOwner | QFileDevice::ExeOwner
                                        | QFileDevice::ReadGroup | QFileDevice::ExeGroup
                                        | QFileDevice::ReadOther | QFileDevice::ExeOther);
    }
    return path;
}

QByteArray readResource(const QString &path)
{
    QFile file(path);
    if (!file.open(QIODevice::ReadOnly)) {
        return {};
    }
    return file.readAll();
}

QByteArray kcmDesktop(const QByteArray &execLine)
{
    return QByteArrayLiteral("[Desktop Entry]\nType=Service\nName=Fake KCM\nExec=") + execLine + "\n";
}

QStringList readLogLines(const QString &path)
{
    QFile file(path);
    if (!file.open(QIODevice::ReadOnly | QIODevice::Text)) {
        return {};
    }
    QStringList lines = QString::fromUtf8(file.readAll()).split(QLatin1Char('\n'));
    if (!lines.isEmpty() && lines.constLast().isEmpty()) {
        lines.removeLast();
    }
    return lines;
}
} // namespace

class SettingsBackendTest final : public QObject
{
    Q_OBJECT

private slots:
    void initTestCase();
    void cleanup();

    void catalogIsCompleteAndWellFormed();
    void requiredM2CoverageIsPresent();
    void reportsNothingInstalledHonestly();
    void scansInstalledKcmDesktopFiles();
    void respectsDirectoryPriority();
    void opensModulesThroughFakeHost();
    void openPageLaunchesFirstAvailableModule();
    void aboutRowsUseLiveSystemFiles();
    void rejectsMalformedCatalogs();
    void refreshPicksUpNewModules();

private:
    static QByteArray qrcCatalog();

    QTemporaryDir m_sandbox;
    QString m_appDir;
    QString m_emptyDir;
    QString m_osRelease;
    QString m_dpkgStatus;
    QString m_fakeHost;
    QString m_fakeLog;
};

QByteArray SettingsBackendTest::qrcCatalog()
{
    return readResource(QStringLiteral(":/data/catalog.json"));
}

void SettingsBackendTest::initTestCase()
{
    QVERIFY(m_sandbox.isValid());
    const QString rootPath = m_sandbox.path();
    m_appDir = rootPath + QStringLiteral("/apps");
    m_emptyDir = rootPath + QStringLiteral("/empty");
    QDir().mkpath(m_appDir);
    QDir().mkpath(m_emptyDir);
    m_osRelease = rootPath + QStringLiteral("/os-release");
    m_dpkgStatus = rootPath + QStringLiteral("/status");
    m_fakeHost = rootPath + QStringLiteral("/bin/systemsettings");
    m_fakeLog = rootPath + QStringLiteral("/fake-host.log");

    QVERIFY(!writeFile(m_osRelease,
                       QByteArrayLiteral("PRETTY_NAME=\"Mzansi OS 0.1.0 (Development)\"\n"
                                         "NAME=\"Mzansi OS\"\n"
                                         "VERSION=\"0.1.0 (Development)\"\n"
                                         "ID=mzansi\n")).isEmpty());
    QVERIFY(!writeFile(m_dpkgStatus,
                       QByteArrayLiteral("Package: plasma-workspace\n"
                                         "Status: install ok installed\n"
                                         "Version: 4:6.6.7-0ubuntu0.1\n"
                                         "\n"
                                         "Package: mzansi-start\n"
                                         "Version: 0.1.0\n"
                                         "\n")).isEmpty());
    QVERIFY(!writeFile(m_fakeHost, QByteArrayLiteral("#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$MZANSI_FAKE_LOG\"\n"), true).isEmpty());

    qputenv("MZANSI_SETTINGS_APP_DIRS", m_emptyDir.toUtf8());
    qputenv("MZANSI_SETTINGS_OS_RELEASE", m_osRelease.toUtf8());
    qputenv("MZANSI_SETTINGS_DPKG_STATUS", m_dpkgStatus.toUtf8());
    qputenv("MZANSI_SETTINGS_SYSTEMSETTINGS", m_fakeHost.toUtf8());
    qputenv("MZANSI_FAKE_LOG", m_fakeLog.toUtf8());
}

void SettingsBackendTest::cleanup()
{
    qputenv("MZANSI_SETTINGS_APP_DIRS", m_emptyDir.toUtf8());
    QFile::remove(m_fakeLog);
}

void SettingsBackendTest::catalogIsCompleteAndWellFormed()
{
    QVERIFY(!qrcCatalog().isEmpty());
    SettingsBackend backend;
    QVERIFY2(backend.errorMessage().isEmpty(), qPrintable(backend.errorMessage()));
    QCOMPARE(backend.groups().size(), 3);
    QVERIFY(backend.pageList().size() >= 15);
    QVERIFY(backend.totalModuleCount() >= 35);

    QSet<QString> pageIds;
    QSet<QString> moduleIds;
    for (const SettingsPage &page : backend.pageList()) {
        QVERIFY(!page.id.isEmpty());
        QVERIFY(!pageIds.contains(page.id));
        pageIds.insert(page.id);
        QVERIFY(!page.title.isEmpty());
        QVERIFY(!page.subtitle.isEmpty());
        QVERIFY(!page.icon.isEmpty());
        QVERIFY(!page.overview.isEmpty());
        if (page.kind == QLatin1String("modules") || page.kind == QLatin1String("privacy")) {
            QVERIFY(!page.modules.isEmpty());
        }
        for (const SettingsModule &module : page.modules) {
            QVERIFY(module.id.startsWith(QLatin1String("kcm_")));
            QVERIFY(!module.title.isEmpty());
            QVERIFY(!module.description.isEmpty());
            QVERIFY2(!moduleIds.contains(module.id), qPrintable(module.id));
            moduleIds.insert(module.id);
        }
    }

    // Every page's declared group exists.
    QSet<QString> groupIds;
    for (const QVariant &group : backend.groups()) {
        groupIds.insert(group.toMap().value(QStringLiteral("id")).toString());
    }
    for (const SettingsPage &page : backend.pageList()) {
        QVERIFY2(groupIds.contains(page.group), qPrintable(page.id));
    }
    // The privacy skeleton must be clearly labelled as a preview.
    const SettingsPage *privacy = nullptr;
    for (const SettingsPage &page : backend.pageList()) {
        if (page.id == QLatin1String("privacy")) {
            privacy = &page;
        }
    }
    QVERIFY(privacy != nullptr);
    QVERIFY(privacy->kind == QLatin1String("privacy"));
    QVERIFY(!privacy->notice.isEmpty());
}

void SettingsBackendTest::requiredM2CoverageIsPresent()
{
    SettingsBackend backend;
    QSet<QString> availableInCatalog;
    for (const SettingsPage &page : backend.pageList()) {
        for (const SettingsModule &module : page.modules) {
            availableInCatalog.insert(module.id);
        }
    }
    const QStringList required = {
        QStringLiteral("kcm_kscreen"),                // Display
        QStringLiteral("kcm_pulseaudio"),             // Sound
        QStringLiteral("kcm_networkmanagement"),      // Network
        QStringLiteral("kcm_bluetooth"),              // Bluetooth
        QStringLiteral("kcm_keyboard"),               // Keyboard
        QStringLiteral("kcm_mouse"),                  // Mouse
        QStringLiteral("kcm_touchpad"),               // Touchpad
        QStringLiteral("kcm_printer_manager"),        // Printers
        QStringLiteral("kcm_users"),                  // Accounts
        QStringLiteral("kcm_recentFiles"),            // Privacy (KDE module)
        QStringLiteral("kcm_baloofile"),              // Privacy (KDE module)
        QStringLiteral("kcm_access"),                 // Accessibility
        QStringLiteral("kcm_powerdevilprofilesconfig"), // Power management
    };
    for (const QString &id : required) {
        QVERIFY2(availableInCatalog.contains(id), qPrintable(id));
    }
    // The catalog is a front end over real KDE modules only: no faked Mzansi
    // security/storage/update/apps pages are listed before their backends exist.
    for (const QString &id : availableInCatalog) {
        QVERIFY2(id.startsWith(QLatin1String("kcm_")), qPrintable(id));
    }
}

void SettingsBackendTest::reportsNothingInstalledHonestly()
{
    SettingsBackend backend;
    QCOMPARE(backend.availableModuleCount(), 0);
    QVERIFY(backend.totalModuleCount() > 0);
    QCOMPARE(backend.openModule(QStringLiteral("kcm_kscreen")), false);
    QVERIFY(backend.errorMessage().contains(QStringLiteral("not installed")));
    backend.clearError();
    QVERIFY(backend.errorMessage().isEmpty());

    // Removing the host executable must also make modules unavailable.
    qputenv("MZANSI_SETTINGS_APP_DIRS", m_appDir.toUtf8());
    QVERIFY(!writeFile(m_appDir + QStringLiteral("/kcm_kscreen.desktop"),
                       kcmDesktop("systemsettings kcm_kscreen")).isEmpty());
    qputenv("MZANSI_SETTINGS_SYSTEMSETTINGS", QByteArrayLiteral("/nonexistent/systemsettings"));
    backend.refresh();
    QCOMPARE(backend.moduleAvailable(QStringLiteral("kcm_kscreen")), false);
    QCOMPARE(backend.availableModuleCount(), 0);
    QVERIFY(!backend.openSystemSettings());
    QVERIFY(backend.errorMessage().contains(QStringLiteral("not installed")));
    qputenv("MZANSI_SETTINGS_SYSTEMSETTINGS", m_fakeHost.toUtf8());
}

void SettingsBackendTest::scansInstalledKcmDesktopFiles()
{
    qputenv("MZANSI_SETTINGS_APP_DIRS", m_appDir.toUtf8());
    QDir(m_appDir).removeRecursively();
    QDir().mkpath(m_appDir);
    QVERIFY(!writeFile(m_appDir + QStringLiteral("/kcm_kscreen.desktop"),
                       kcmDesktop("systemsettings kcm_kscreen")).isEmpty());
    QVERIFY(!writeFile(m_appDir + QStringLiteral("/kcm_baloofile.desktop"),
                       kcmDesktop("systemsettings kcm_baloofile")).isEmpty());
    // A KCM whose module host is not installed must stay unavailable.
    QVERIFY(!writeFile(m_appDir + QStringLiteral("/kcm_kded.desktop"),
                       kcmDesktop("mzansi-no-such-kcm-host kcm_kded")).isEmpty());
    // Unrelated files and modules outside the catalog are ignored.
    QVERIFY(!writeFile(m_appDir + QStringLiteral("/org.kde.dolphin.desktop"),
                       QByteArrayLiteral("[Desktop Entry]\nExec=dolphin\n")).isEmpty());
    QVERIFY(!writeFile(m_appDir + QStringLiteral("/kcm_somethingelse.desktop"),
                       kcmDesktop("systemsettings kcm_somethingelse")).isEmpty());

    SettingsBackend backend;
    backend.refresh();
    QCOMPARE(backend.moduleAvailable(QStringLiteral("kcm_kscreen")), true);
    QCOMPARE(backend.moduleAvailable(QStringLiteral("kcm_baloofile")), true);
    QCOMPARE(backend.moduleAvailable(QStringLiteral("kcm_kded")), false);
    QCOMPARE(backend.availableModuleCount(), 2);
    QVERIFY(backend.installedModuleIds().contains(QStringLiteral("kcm_somethingelse")));

    // The QML-facing page model must mark the same modules available.
    int seenAvailable = 0;
    for (const QVariant &pageValue : backend.pages()) {
        for (const QVariant &moduleValue : pageValue.toMap().value(QStringLiteral("modules")).toList()) {
            const QVariantMap module = moduleValue.toMap();
            if (module.value(QStringLiteral("id")).toString() == QLatin1String("kcm_kscreen")) {
                QCOMPARE(module.value(QStringLiteral("available")).toBool(), true);
                ++seenAvailable;
            }
            if (module.value(QStringLiteral("id")).toString() == QLatin1String("kcm_bluetooth")) {
                QCOMPARE(module.value(QStringLiteral("available")).toBool(), false);
                ++seenAvailable;
            }
        }
    }
    QCOMPARE(seenAvailable, 2);
}

void SettingsBackendTest::respectsDirectoryPriority()
{
    QTemporaryDir high;
    QTemporaryDir low;
    QVERIFY(high.isValid() && low.isValid());
    QVERIFY(!writeFile(high.filePath(QStringLiteral("kcm_kscreen.desktop")),
                       kcmDesktop("mzansi-no-such-kcm-host kcm_kscreen")).isEmpty());
    QVERIFY(!writeFile(low.filePath(QStringLiteral("kcm_kscreen.desktop")),
                       kcmDesktop("systemsettings kcm_kscreen")).isEmpty());
    const QByteArray dirs = (high.path() + QLatin1Char(':') + low.path()).toUtf8();
    qputenv("MZANSI_SETTINGS_APP_DIRS", dirs);

    SettingsBackend backend;
    // The first directory's override wins even though its host is missing.
    QCOMPARE(backend.moduleAvailable(QStringLiteral("kcm_kscreen")), false);
    QCOMPARE(backend.availableModuleCount(), 0);
    // Removing the override exposes the lower-priority working module.
    QVERIFY(QFile::remove(high.filePath(QStringLiteral("kcm_kscreen.desktop"))));
    backend.refresh();
    QCOMPARE(backend.moduleAvailable(QStringLiteral("kcm_kscreen")), true);
    QCOMPARE(backend.availableModuleCount(), 1);
}

void SettingsBackendTest::opensModulesThroughFakeHost()
{
    qputenv("MZANSI_SETTINGS_APP_DIRS", m_appDir.toUtf8());
    QDir(m_appDir).removeRecursively();
    QDir().mkpath(m_appDir);
    QVERIFY(!writeFile(m_appDir + QStringLiteral("/kcm_kscreen.desktop"),
                       kcmDesktop("systemsettings kcm_kscreen")).isEmpty());
    QVERIFY(!writeFile(m_appDir + QStringLiteral("/kcm_pulseaudio.desktop"),
                       kcmDesktop("systemsettings kcm_pulseaudio")).isEmpty());

    SettingsBackend backend;
    backend.refresh();
    QFile::remove(m_fakeLog);

    QVERIFY(backend.openModule(QStringLiteral("kcm_kscreen")));
    QVERIFY(backend.errorMessage().isEmpty());
    QTRY_COMPARE_WITH_TIMEOUT(readLogLines(m_fakeLog), QStringList({QStringLiteral("kcm_kscreen")}), 5000);

    QVERIFY(backend.openSystemSettings());
    QTRY_COMPARE_WITH_TIMEOUT(readLogLines(m_fakeLog),
                              QStringList({QStringLiteral("kcm_kscreen"), QString()}), 5000);

    // Unknown and not-installed modules fail without spawning anything.
    QVERIFY(!backend.openModule(QStringLiteral("kcm_not_in_catalog")));
    QVERIFY(backend.errorMessage().contains(QStringLiteral("Unknown settings module")));
    QVERIFY(!backend.openModule(QStringLiteral("kcm_bluetooth")));
    QVERIFY(backend.errorMessage().contains(QStringLiteral("not installed")));
    QCOMPARE(readLogLines(m_fakeLog).size(), 2);
}

void SettingsBackendTest::openPageLaunchesFirstAvailableModule()
{
    qputenv("MZANSI_SETTINGS_APP_DIRS", m_appDir.toUtf8());
    QDir(m_appDir).removeRecursively();
    QDir().mkpath(m_appDir);
    // Appearance lists several modules; only the wallpaper KCM is present.
    QVERIFY(!writeFile(m_appDir + QStringLiteral("/kcm_wallpaper.desktop"),
                       kcmDesktop("systemsettings kcm_wallpaper")).isEmpty());

    SettingsBackend backend;
    backend.refresh();
    QFile::remove(m_fakeLog);

    QVERIFY(backend.openPage(QStringLiteral("appearance")));
    QTRY_COMPARE_WITH_TIMEOUT(readLogLines(m_fakeLog), QStringList({QStringLiteral("kcm_wallpaper")}), 5000);

    QVERIFY(!backend.openPage(QStringLiteral("sound")));
    QVERIFY(backend.errorMessage().contains(QStringLiteral("No settings modules are installed")));
    QVERIFY(!backend.openPage(QStringLiteral("does-not-exist")));
    QVERIFY(backend.errorMessage().contains(QStringLiteral("Unknown settings page")));

    // The About page falls back to the full KDE System Settings window.
    QVERIFY(backend.openPage(QStringLiteral("about")));
    QTRY_COMPARE_WITH_TIMEOUT(readLogLines(m_fakeLog),
                              QStringList({QStringLiteral("kcm_wallpaper"), QString()}), 5000);
}

void SettingsBackendTest::aboutRowsUseLiveSystemFiles()
{
    SettingsBackend backend;
    QMap<QString, QString> rows;
    for (const QVariant &row : backend.aboutRows()) {
        const QVariantMap map = row.toMap();
        rows.insert(map.value(QStringLiteral("label")).toString(), map.value(QStringLiteral("value")).toString());
    }
    QCOMPARE(rows.value(QStringLiteral("Operating system")), QStringLiteral("Mzansi OS 0.1.0 (Development)"));
    QCOMPARE(rows.value(QStringLiteral("Version")), QStringLiteral("0.1.0 (Development)"));
    QCOMPARE(rows.value(QStringLiteral("KDE Plasma")), QStringLiteral("6.6.7"));
    QVERIFY(rows.contains(QStringLiteral("Kernel")));
    QVERIFY(rows.contains(QStringLiteral("Architecture")));
    QVERIFY(rows.contains(QStringLiteral("Host name")));
    QVERIFY(rows.contains(QStringLiteral("User")));

    // Rewriting os-release is picked up on refresh, not cached at build time.
    QVERIFY(!writeFile(m_osRelease,
                       QByteArrayLiteral("PRETTY_NAME=\"Mzansi OS 0.2.0 (Beta)\"\nVERSION=\"0.2.0 (Beta)\"\n")).isEmpty());
    backend.refresh();
    rows.clear();
    for (const QVariant &row : backend.aboutRows()) {
        const QVariantMap map = row.toMap();
        rows.insert(map.value(QStringLiteral("label")).toString(), map.value(QStringLiteral("value")).toString());
    }
    QCOMPARE(rows.value(QStringLiteral("Operating system")), QStringLiteral("Mzansi OS 0.2.0 (Beta)"));
    QCOMPARE(rows.value(QStringLiteral("Version")), QStringLiteral("0.2.0 (Beta)"));
    // The package-derived Plasma row is unchanged because dpkg status did not change.
    QCOMPARE(rows.value(QStringLiteral("KDE Plasma")), QStringLiteral("6.6.7"));

    QVERIFY(!writeFile(m_osRelease,
                       QByteArrayLiteral("PRETTY_NAME=\"Mzansi OS 0.1.0 (Development)\"\n"
                                         "NAME=\"Mzansi OS\"\n"
                                         "VERSION=\"0.1.0 (Development)\"\n"
                                         "ID=mzansi\n")).isEmpty());
}

void SettingsBackendTest::rejectsMalformedCatalogs()
{
    SettingsBackend backend;
    const int pagesBefore = static_cast<int>(backend.pageList().size());
    const QByteArray original = qrcCatalog();
    QVERIFY(!original.isEmpty());

    QString error;
    QVERIFY(!backend.loadCatalog(QByteArrayLiteral("{ this is not json"), &error));
    QVERIFY(!error.isEmpty());
    QVERIFY(!backend.errorMessage().isEmpty());
    QCOMPARE(static_cast<int>(backend.pageList().size()), pagesBefore);

    QVERIFY(!backend.loadCatalog(QByteArrayLiteral("{\"groups\":[],\"pages\":[]}")));
    QCOMPARE(static_cast<int>(backend.pageList().size()), pagesBefore);

    // Duplicate page ids are rejected as a catalog bug.
    QVERIFY(!backend.loadCatalog(QByteArrayLiteral(
        "{\"groups\":[{\"id\":\"g\",\"title\":\"G\"}],\"pages\":["
        "{\"id\":\"a\",\"group\":\"g\",\"title\":\"A\"},{\"id\":\"a\",\"group\":\"g\",\"title\":\"A2\"}]}")));
    QCOMPARE(static_cast<int>(backend.pageList().size()), pagesBefore);

    // A valid minimal catalog replaces the catalog.
    QVERIFY2(backend.loadCatalog(QByteArrayLiteral(
        "{\"groups\":[{\"id\":\"g\",\"title\":\"Group\"}],\"pages\":["
        "{\"id\":\"one\",\"group\":\"g\",\"title\":\"One\",\"subtitle\":\"Sub\",\"icon\":\"display\",\"modules\":["
        "{\"id\":\"kcm_kscreen\",\"title\":\"Display\",\"description\":\"Desc\"}]}]}")), qPrintable(backend.errorMessage()));
    QCOMPARE(static_cast<int>(backend.pageList().size()), 1);
    QCOMPARE(backend.totalModuleCount(), 1);
    QVERIFY(backend.errorMessage().isEmpty());

    // Restoring the shipped catalog works and reports the full page set again.
    QVERIFY(backend.loadCatalog(original));
    QCOMPARE(static_cast<int>(backend.pageList().size()), pagesBefore);
}

void SettingsBackendTest::refreshPicksUpNewModules()
{
    qputenv("MZANSI_SETTINGS_APP_DIRS", m_appDir.toUtf8());
    QDir(m_appDir).removeRecursively();
    QDir().mkpath(m_appDir);

    SettingsBackend backend;
    QCOMPARE(backend.availableModuleCount(), 0);
    QSignalSpy spy(&backend, &SettingsBackend::catalogChanged);
    QVERIFY(!writeFile(m_appDir + QStringLiteral("/kcm_mouse.desktop"),
                       kcmDesktop("systemsettings kcm_mouse")).isEmpty());
    backend.refresh();
    QCOMPARE(spy.count(), 1);
    QCOMPARE(backend.availableModuleCount(), 1);
    QCOMPARE(backend.moduleAvailable(QStringLiteral("kcm_mouse")), true);
}

QTEST_GUILESS_MAIN(SettingsBackendTest)
#include "test_settingsbackend.moc"
