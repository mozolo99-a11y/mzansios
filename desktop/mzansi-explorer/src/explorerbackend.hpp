#pragma once

#include <QDateTime>
#include <QHash>
#include <QList>
#include <QObject>
#include <QPointer>
#include <QString>
#include <QStringList>
#include <QUrl>
#include <QVariantList>
#include <QVariantMap>

class KFileItem;
class KFilePlacesModel;
class KJob;
namespace KIO
{
class ListJob;
}

/// One item shown by Mzansi Explorer, normalised from a KIO UDSEntry /
/// KFileItem so QML never has to deal with KIO types.
struct ExplorerEntry
{
    QString name;
    QString url;
    QString location; // parent location, shown for search results
    QString mimeType;
    QString mimeComment;
    QString iconName;
    QString sizeText;
    QString modifiedText;
    QString permissionsText;
    QString owner;
    QString group;
    QString targetUrl;
    qint64 size = 0;
    QDateTime modified;
    bool isDir = false;
    bool isLink = false;
    bool isHidden = false;
    bool isLocal = false;
    bool isReadable = true;
    bool isWritable = false;
    bool isExecutable = false;
    bool isArchive = false;
};

/// Backend for Mzansi Explorer.
///
/// Navigation, listing, file operations, search and file opening all go
/// through KIO, places and devices come from KFilePlacesModel/Solid, and
/// search uses Baloo's query URL (with a bounded KIO recursive filename
/// search as fallback when the index has no answer). Nothing here invokes a
/// shell and nothing runs with elevated privileges.
class ExplorerBackend final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString currentUrl READ currentUrl NOTIFY locationChanged)
    Q_PROPERTY(QString displayUrl READ displayUrl NOTIFY locationChanged)
    Q_PROPERTY(QString locationEditText READ locationEditText NOTIFY locationChanged)
    Q_PROPERTY(QVariantList entries READ entries NOTIFY entriesChanged)
    Q_PROPERTY(QVariantList places READ places NOTIFY placesChanged)
    Q_PROPERTY(QVariantList breadcrumbs READ breadcrumbs NOTIFY locationChanged)
    Q_PROPERTY(bool loading READ loading NOTIFY loadingChanged)
    Q_PROPERTY(bool canGoBack READ canGoBack NOTIFY historyChanged)
    Q_PROPERTY(bool canGoForward READ canGoForward NOTIFY historyChanged)
    Q_PROPERTY(bool canGoUp READ canGoUp NOTIFY locationChanged)
    Q_PROPERTY(bool isSearch READ isSearch NOTIFY locationChanged)
    Q_PROPERTY(QString searchQuery READ searchQuery NOTIFY locationChanged)
    Q_PROPERTY(bool isLocalFolder READ isLocalFolder NOTIFY locationChanged)
    Q_PROPERTY(QString errorMessage READ errorMessage NOTIFY errorMessageChanged)
    Q_PROPERTY(QString statusMessage READ statusMessage NOTIFY statusChanged)
    Q_PROPERTY(bool hasClipboard READ hasClipboard NOTIFY clipboardChanged)
    Q_PROPERTY(bool clipboardIsCut READ clipboardIsCut NOTIFY clipboardChanged)
    Q_PROPERTY(int clipboardCount READ clipboardCount NOTIFY clipboardChanged)
    Q_PROPERTY(bool showHidden READ showHidden WRITE setShowHidden NOTIFY showHiddenChanged)
    Q_PROPERTY(QString userName READ userName CONSTANT)
    Q_PROPERTY(QString hostName READ hostName CONSTANT)
    Q_PROPERTY(QString avatarInitials READ avatarInitials CONSTANT)
    Q_PROPERTY(QString homeUrl READ homeUrl CONSTANT)

public:
    explicit ExplorerBackend(QObject *parent = nullptr);
    ~ExplorerBackend() override;

    [[nodiscard]] QString currentUrl() const;
    [[nodiscard]] QString displayUrl() const;
    [[nodiscard]] QString locationEditText() const;
    [[nodiscard]] QVariantList entries() const;
    [[nodiscard]] QVariantList places() const;
    [[nodiscard]] QVariantList breadcrumbs() const;
    [[nodiscard]] bool loading() const;
    [[nodiscard]] bool canGoBack() const;
    [[nodiscard]] bool canGoForward() const;
    [[nodiscard]] bool canGoUp() const;
    [[nodiscard]] bool isSearch() const;
    [[nodiscard]] QString searchQuery() const;
    [[nodiscard]] bool isLocalFolder() const;
    [[nodiscard]] QString errorMessage() const;
    [[nodiscard]] QString statusMessage() const;
    [[nodiscard]] bool hasClipboard() const;
    [[nodiscard]] bool clipboardIsCut() const;
    [[nodiscard]] int clipboardCount() const;
    [[nodiscard]] bool showHidden() const;
    void setShowHidden(bool show);
    [[nodiscard]] QString userName() const;
    [[nodiscard]] QString hostName() const;
    [[nodiscard]] QString avatarInitials() const;
    [[nodiscard]] QString homeUrl() const;

    /// Navigate to a URL or a user-typed path (local path, file://, smb://, sftp://...).
    Q_INVOKABLE void openUrl(const QString &url);

    /// Activate an entry: folders are opened, files go to their default application.
    Q_INVOKABLE void openEntry(const QString &url, bool isDir);

    Q_INVOKABLE void openContainingFolder(const QString &url);
    Q_INVOKABLE void up();
    Q_INVOKABLE void back();
    Q_INVOKABLE void forward();
    Q_INVOKABLE void refresh();
    Q_INVOKABLE void goHome();

    /// Search the current local folder (Baloo index, bounded KIO fallback).
    Q_INVOKABLE void search(const QString &query);

    /// Property sheet data for one entry URL.
    Q_INVOKABLE QVariantMap properties(const QString &url);

    Q_INVOKABLE void createFolder(const QString &name);
    Q_INVOKABLE void renameEntry(const QString &url, const QString &newName);
    Q_INVOKABLE void trashEntries(const QStringList &urls);
    Q_INVOKABLE void deleteEntries(const QStringList &urls);
    Q_INVOKABLE void copyEntries(const QStringList &urls);
    Q_INVOKABLE void cutEntries(const QStringList &urls);
    Q_INVOKABLE void paste();
    Q_INVOKABLE void activatePlace(const QString &url);
    Q_INVOKABLE void ejectPlace(const QString &url);
    Q_INVOKABLE void openInTerminal();
    Q_INVOKABLE void clearError();
    Q_INVOKABLE void clearClipboard();

    /// Snapshot for tests and diagnostics.
    [[nodiscard]] QList<ExplorerEntry> entryList() const;
    [[nodiscard]] bool isLoading() const;

signals:
    void locationChanged();
    void entriesChanged();
    void placesChanged();
    void loadingChanged();
    void historyChanged();
    void errorMessageChanged();
    void statusChanged();
    void clipboardChanged();
    void showHiddenChanged();
    void activityChanged();
    void scanFinished();
    void operationFinished(bool ok, const QString &message);

private slots:
    void rebuildPlaces();

private:
    static QUrl normaliseInput(const QString &text);
    static bool isSearchUrl(const QUrl &url);
    static QString formatPermissions(unsigned int mode);
    static QUrl childUrl(const QUrl &dir, const QString &name);
    static QUrl parentUrl(const QUrl &url);
    static bool archiveMime(const QString &mimeType);
    void navigateTo(const QUrl &url, bool recordHistory);
    void startListing(const QUrl &url);
    void finishListing(KIO::ListJob *job);
    void startRecursiveSearch(const QUrl &origin, const QString &query);
    void finishRecursiveSearch(KIO::ListJob *job, const QUrl &origin, const QString &query);
    void appendEntry(const KFileItem &item, const QUrl &baseUrl, const QString &location, bool isSearchResult);
    void sortAndPublishEntries();
    void rebuildBreadcrumbs();
    void setLoading(bool loading);
    void setError(const QString &message);
    void setStatus(const QString &message);
    void refreshAfterOperation();
    void watchOperation(KJob *job, const QString &failurePrefix, const QString &successMessage, bool clearClipboardOnSuccess = false);
    [[nodiscard]] const ExplorerEntry *findEntry(const QString &url) const;
    [[nodiscard]] QVariantMap describeEntry(const ExplorerEntry &entry) const;
    [[nodiscard]] QVariantMap describeProperties(const ExplorerEntry &entry) const;
    [[nodiscard]] QString statusForEntries() const;
    [[nodiscard]] QString friendlyLocation(const QUrl &url) const;
    static QString searchTitle(const QUrl &url);
    static QString itemCountText(int count);

    KFilePlacesModel *m_placesModel = nullptr;
    QList<ExplorerEntry> m_entries;
    QVariantList m_places;
    QVariantList m_breadcrumbs;
    QList<QUrl> m_back;
    QList<QUrl> m_forward;
    QUrl m_currentUrl;
    QUrl m_searchOrigin;
    QUrl m_pendingUrl;
    QPointer<KIO::ListJob> m_listJob;
    QPointer<KIO::ListJob> m_recursiveJob;
    bool m_loading = false;
    bool m_fallbackSearch = false;
    bool m_listingSearch = false;
    QString m_searchQuery;
    QString m_errorMessage;
    QString m_statusMessage;
    QString m_clipboardNotice;
    QStringList m_clipboard;
    bool m_clipboardCut = false;
    bool m_showHidden = false;
    QString m_userName;
    QString m_hostName;
    QString m_avatarInitials;
    QString m_homeUrl;
};
