#pragma once

#include <QHash>
#include <QList>
#include <QObject>
#include <QString>
#include <QStringList>
#include <QVariantList>
#include <QVariantMap>

/// One settings module (a KDE KCM, or a module contributed by a Mzansi
/// package) that is referenced by a hub page in the catalog.
struct SettingsModule
{
    QString id;
    QString title;
    QString description;
    QString keywords;
};

/// One page of the Mzansi Settings hub.
struct SettingsPage
{
    QString id;
    QString group;
    QString title;
    QString subtitle;
    QString icon;
    QString kind = QStringLiteral("modules");
    QString overview;
    QString notice;
    QString keywords;
    QList<SettingsModule> modules;
};

/// Backend for the Mzansi Settings hub.
///
/// The hub is a curated front end over the real KDE control modules: it never
/// re-implements a setting, it detects which KCMs are actually installed on
/// the running system, gives honest "not installed" labels for the rest, and
/// opens a module through its own KDE module host (systemsettings/kcmshell6)
/// without invoking a shell. Live "About" information is read from os-release,
/// the kernel and the installed package database.
class SettingsBackend final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QVariantList groups READ groups NOTIFY catalogChanged)
    Q_PROPERTY(QVariantList pages READ pages NOTIFY catalogChanged)
    Q_PROPERTY(QVariantList aboutRows READ aboutRows NOTIFY catalogChanged)
    Q_PROPERTY(QString headerText READ headerText CONSTANT)
    Q_PROPERTY(QString errorMessage READ errorMessage NOTIFY errorMessageChanged)
    Q_PROPERTY(int availableModuleCount READ availableModuleCount NOTIFY catalogChanged)
    Q_PROPERTY(int totalModuleCount READ totalModuleCount NOTIFY catalogChanged)

public:
    explicit SettingsBackend(QObject *parent = nullptr);

    [[nodiscard]] QVariantList groups() const;
    [[nodiscard]] QVariantList pages() const;
    [[nodiscard]] QVariantList aboutRows() const;
    [[nodiscard]] QString headerText() const;
    [[nodiscard]] QString errorMessage() const;
    [[nodiscard]] int availableModuleCount() const;
    [[nodiscard]] int totalModuleCount() const;

    /// Parse a catalog JSON document and replace the current catalog.
    bool loadCatalog(const QByteArray &json, QString *error = nullptr);

    /// Launch the KCM behind a module id (for example kcm_kscreen) through the
    /// module's own desktop Exec host (systemsettings or kcmshell6).
    Q_INVOKABLE bool openModule(const QString &moduleId);

    /// Launch the first available module of a hub page.
    Q_INVOKABLE bool openPage(const QString &pageId);

    /// Launch the full KDE System Settings window.
    Q_INVOKABLE bool openSystemSettings();

    /// Rescan installed KCM desktop files and reload live system information.
    Q_INVOKABLE void refresh();

    Q_INVOKABLE void clearError();

    /// Test and diagnostic helpers.
    [[nodiscard]] bool moduleAvailable(const QString &moduleId) const;
    [[nodiscard]] QStringList installedModuleIds() const;
    [[nodiscard]] QString resolvedProgram(const QString &program) const;
    [[nodiscard]] const QList<SettingsPage> &pageList() const;

signals:
    void catalogChanged();
    void errorMessageChanged();

private:
    static QStringList applicationDirs();
    static QVariantMap parseOsRelease(const QString &text);
    static QString packageVersion(const QString &package);
    static QStringList splitCommandLine(const QString &line);
    void scanInstalledModules();
    void loadAboutRows();
    void setError(const QString &message);
    bool launchProgram(const QString &program, const QStringList &arguments);
    [[nodiscard]] const SettingsPage *findPage(const QString &id) const;
    [[nodiscard]] const SettingsModule *findModule(const QString &id) const;
    [[nodiscard]] QString moduleExec(const QString &moduleId) const;

    QList<SettingsPage> m_pages;
    QVariantList m_groups;
    QVariantList m_aboutRows;
    QHash<QString, QString> m_installed; // module id -> Exec= line
    QString m_headerText;
    QString m_errorMessage;
};
