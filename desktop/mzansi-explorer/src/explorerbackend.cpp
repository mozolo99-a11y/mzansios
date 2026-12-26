#include "explorerbackend.hpp"

#include <Baloo/Query>
#include <KFileItem>
#include <KIO/CopyJob>
#include <KIO/DeleteJob>
#include <KIO/Global>
#include <KIO/ListJob>
#include <KIO/MkdirJob>
#include <KIO/OpenUrlJob>
#include <KIO/SimpleJob>
#include <KJob>
#include <QDir>
#include <QLocale>
#include <QMimeDatabase>
#include <QProcess>
#include <QStandardPaths>
#include <QSysInfo>
#include <QUrlQuery>
#include <kfileplacesmodel.h>

#include <algorithm>
#include <pwd.h>
#include <sys/stat.h>
#include <unistd.h>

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

QString placeGroupLabel(KFilePlacesModel::GroupType type)
{
    switch (type) {
    case KFilePlacesModel::PlacesType:
        return ExplorerBackend::tr("Places");
    case KFilePlacesModel::RemoteType:
        return ExplorerBackend::tr("Remote");
    case KFilePlacesModel::RecentlySavedType:
        return ExplorerBackend::tr("Recent");
    case KFilePlacesModel::SearchForType:
        return ExplorerBackend::tr("Saved searches");
    case KFilePlacesModel::DevicesType:
        return ExplorerBackend::tr("Devices");
    case KFilePlacesModel::RemovableDevicesType:
        return ExplorerBackend::tr("Removable devices");
    case KFilePlacesModel::TagsType:
        return ExplorerBackend::tr("Tags");
    case KFilePlacesModel::UnknownType:
        break;
    }
    return ExplorerBackend::tr("Other");
}

QString permChar(bool set, QChar value)
{
    return set ? QString(value) : QStringLiteral("-");
}
} // namespace

ExplorerBackend::ExplorerBackend(QObject *parent)
    : QObject(parent)
{
    m_userName = currentUserName();
    m_hostName = QSysInfo::machineHostName();
    const QStringList parts = m_userName.split(QLatin1Char(' '), Qt::SkipEmptyParts);
    m_avatarInitials = (parts.size() >= 2 ? parts.first().left(1) + parts.at(1).left(1) : m_userName.left(2)).toUpper();
    if (m_avatarInitials.isEmpty()) {
        m_avatarInitials = QStringLiteral("MZ");
    }
    m_homeUrl = QUrl::fromLocalFile(QDir::homePath()).toString();

    m_placesModel = new KFilePlacesModel(this);
    connect(m_placesModel, &QAbstractItemModel::rowsInserted, this, &ExplorerBackend::rebuildPlaces);
    connect(m_placesModel, &QAbstractItemModel::rowsRemoved, this, &ExplorerBackend::rebuildPlaces);
    connect(m_placesModel, &QAbstractItemModel::dataChanged, this, &ExplorerBackend::rebuildPlaces);
    connect(m_placesModel, &QAbstractItemModel::modelReset, this, &ExplorerBackend::rebuildPlaces);
    connect(m_placesModel, &QAbstractItemModel::layoutChanged, this, &ExplorerBackend::rebuildPlaces);
    rebuildPlaces();

    navigateTo(QUrl::fromLocalFile(QDir::homePath()), false);
}

ExplorerBackend::~ExplorerBackend()
{
    if (m_listJob) {
        m_listJob->kill();
        m_listJob = nullptr;
    }
    if (m_recursiveJob) {
        m_recursiveJob->kill();
        m_recursiveJob = nullptr;
    }
}

// ------------------------------------------------------------------ state ---

QString ExplorerBackend::currentUrl() const
{
    return m_currentUrl.toString();
}

QString ExplorerBackend::displayUrl() const
{
    if (isSearchUrl(m_currentUrl)) {
        return tr("Search: %1").arg(m_searchQuery);
    }
    if (m_currentUrl.isLocalFile()) {
        const QString path = m_currentUrl.toLocalFile();
        const QString home = QDir::homePath();
        if (path == home) {
            return tr("Home");
        }
        if (path.startsWith(home + QLatin1Char('/'))) {
            return tr("Home") + path.mid(home.size());
        }
        return path.isEmpty() ? QStringLiteral("/") : path;
    }
    return m_currentUrl.toDisplayString();
}

QString ExplorerBackend::locationEditText() const
{
    if (isSearchUrl(m_currentUrl)) {
        return tr("Search: %1").arg(m_searchQuery);
    }
    if (m_currentUrl.isLocalFile()) {
        return m_currentUrl.toLocalFile();
    }
    return m_currentUrl.toString();
}

QVariantList ExplorerBackend::entries() const
{
    QVariantList list;
    list.reserve(m_entries.size());
    for (const ExplorerEntry &entry : m_entries) {
        if (entry.isHidden && !m_showHidden) {
            continue;
        }
        list.append(describeEntry(entry));
    }
    return list;
}

QList<ExplorerEntry> ExplorerBackend::entryList() const
{
    return m_entries;
}

QVariantList ExplorerBackend::places() const
{
    return m_places;
}

QVariantList ExplorerBackend::breadcrumbs() const
{
    return m_breadcrumbs;
}

bool ExplorerBackend::loading() const
{
    return m_loading;
}

bool ExplorerBackend::isLoading() const
{
    return m_loading;
}

bool ExplorerBackend::canGoBack() const
{
    return !m_back.isEmpty();
}

bool ExplorerBackend::canGoForward() const
{
    return !m_forward.isEmpty();
}

bool ExplorerBackend::canGoUp() const
{
    if (!m_currentUrl.isValid() || isSearchUrl(m_currentUrl)) {
        return false;
    }
    if (m_currentUrl.isLocalFile()) {
        QString path = m_currentUrl.toLocalFile();
        path = QDir::cleanPath(path.isEmpty() ? QStringLiteral("/") : path);
        return path != QLatin1String("/");
    }
    return parentUrl(m_currentUrl) != m_currentUrl;
}

bool ExplorerBackend::isSearch() const
{
    return isSearchUrl(m_currentUrl);
}

QString ExplorerBackend::searchQuery() const
{
    return m_searchQuery;
}

bool ExplorerBackend::isLocalFolder() const
{
    return !isSearchUrl(m_currentUrl) && m_currentUrl.isLocalFile();
}

QString ExplorerBackend::errorMessage() const
{
    return m_errorMessage;
}

QString ExplorerBackend::statusMessage() const
{
    return m_statusMessage;
}

bool ExplorerBackend::hasClipboard() const
{
    return !m_clipboard.isEmpty();
}

bool ExplorerBackend::clipboardIsCut() const
{
    return m_clipboardCut;
}

int ExplorerBackend::clipboardCount() const
{
    return static_cast<int>(m_clipboard.size());
}

bool ExplorerBackend::showHidden() const
{
    return m_showHidden;
}

void ExplorerBackend::setShowHidden(bool show)
{
    if (m_showHidden == show) {
        return;
    }
    m_showHidden = show;
    emit showHiddenChanged();
    emit entriesChanged();
    if (!m_loading) {
        setStatus(statusForEntries());
    }
}

QString ExplorerBackend::userName() const
{
    return m_userName;
}

QString ExplorerBackend::hostName() const
{
    return m_hostName;
}

QString ExplorerBackend::avatarInitials() const
{
    return m_avatarInitials;
}

QString ExplorerBackend::homeUrl() const
{
    return m_homeUrl;
}

// --------------------------------------------------------------- helpers ---

bool ExplorerBackend::isSearchUrl(const QUrl &url)
{
    return url.scheme() == QLatin1String("baloosearch") || url.scheme() == QLatin1String("filenamesearch");
}

QUrl ExplorerBackend::normaliseInput(const QString &text)
{
    QString trimmed = text.trimmed();
    if (trimmed.isEmpty()) {
        return {};
    }
    if (trimmed.startsWith(QLatin1Char('~'))) {
        const QString rest = trimmed.mid(1);
        if (rest.isEmpty() || rest.startsWith(QLatin1Char('/'))) {
            trimmed = QDir::homePath() + rest;
        }
    }
    return QUrl::fromUserInput(trimmed, QDir::homePath(), QUrl::AssumeLocalFile);
}

QUrl ExplorerBackend::childUrl(const QUrl &dir, const QString &name)
{
    QUrl child = dir;
    QString path = dir.path();
    if (path.isEmpty()) {
        path = QStringLiteral("/");
    }
    if (!path.endsWith(QLatin1Char('/'))) {
        path += QLatin1Char('/');
    }
    path += name;
    child.setPath(path);
    child.setQuery(QString());
    child.setFragment(QString());
    return child;
}

QUrl ExplorerBackend::parentUrl(const QUrl &url)
{
    QUrl parent = url;
    QString path = url.path();
    while (path.size() > 1 && path.endsWith(QLatin1Char('/'))) {
        path.chop(1);
    }
    const int slash = path.lastIndexOf(QLatin1Char('/'));
    parent.setPath(slash <= 0 ? QStringLiteral("/") : path.left(slash));
    parent.setQuery(QString());
    parent.setFragment(QString());
    return parent;
}

QString ExplorerBackend::formatPermissions(unsigned int mode)
{
    QString text;
    text += permChar(mode & S_IRUSR, QLatin1Char('r'));
    text += permChar(mode & S_IWUSR, QLatin1Char('w'));
    text += permChar(mode & S_IXUSR, QLatin1Char('x'));
    text += permChar(mode & S_IRGRP, QLatin1Char('r'));
    text += permChar(mode & S_IWGRP, QLatin1Char('w'));
    text += permChar(mode & S_IXGRP, QLatin1Char('x'));
    text += permChar(mode & S_IROTH, QLatin1Char('r'));
    text += permChar(mode & S_IWOTH, QLatin1Char('w'));
    text += permChar(mode & S_IXOTH, QLatin1Char('x'));
    return text;
}

bool ExplorerBackend::archiveMime(const QString &mimeType)
{
    static const QMimeDatabase database;
    const QMimeType mime = database.mimeTypeForName(mimeType);
    if (!mime.isValid()) {
        return false;
    }
    static const QStringList archiveTypes = {
        QStringLiteral("application/zip"),
        QStringLiteral("application/x-tar"),
        QStringLiteral("application/x-7z-compressed"),
        QStringLiteral("application/vnd.rar"),
        QStringLiteral("application/x-rar"),
        QStringLiteral("application/gzip"),
        QStringLiteral("application/x-xz"),
        QStringLiteral("application/zstd"),
        QStringLiteral("application/x-bzip2"),
        QStringLiteral("application/x-lz4"),
        QStringLiteral("application/vnd.debian.binary-package"),
        QStringLiteral("application/x-cpio"),
        QStringLiteral("application/x-archive"),
    };
    for (const QString &type : archiveTypes) {
        if (mime.inherits(type)) {
            return true;
        }
    }
    return false;
}

QString ExplorerBackend::searchTitle(const QUrl &url)
{
    QString title = Baloo::Query::titleFromQueryUrl(url);
    if (title.isEmpty()) {
        const QUrlQuery query(url);
        title = query.queryItemValue(QStringLiteral("query"), QUrl::FullyDecoded);
        if (title.isEmpty()) {
            title = query.queryItemValue(QStringLiteral("search"), QUrl::FullyDecoded);
        }
    }
    return title;
}

QString ExplorerBackend::itemCountText(int count)
{
    return count == 1 ? tr("1 item") : tr("%1 items").arg(count);
}

QString ExplorerBackend::friendlyLocation(const QUrl &url) const
{
    const QUrl parent = parentUrl(url);
    if (parent.isLocalFile()) {
        const QString path = parent.toLocalFile();
        const QString home = QDir::homePath();
        if (path == home) {
            return tr("Home");
        }
        if (path.startsWith(home + QLatin1Char('/'))) {
            return tr("Home") + path.mid(home.size());
        }
        return path.isEmpty() ? QStringLiteral("/") : path;
    }
    return parent.toDisplayString();
}

void ExplorerBackend::setLoading(bool loading)
{
    if (m_loading == loading) {
        return;
    }
    m_loading = loading;
    emit loadingChanged();
}

void ExplorerBackend::setError(const QString &message)
{
    if (m_errorMessage == message) {
        return;
    }
    m_errorMessage = message;
    if (!message.isEmpty()) {
        // Errors are also logged so live-session tests and support logs can
        // see why a location or operation failed, not only the UI banner.
        qWarning("mzansi-explorer: %s", qPrintable(message));
    }
    emit errorMessageChanged();
}

void ExplorerBackend::setStatus(const QString &message)
{
    if (m_statusMessage == message) {
        return;
    }
    m_statusMessage = message;
    emit statusChanged();
}

void ExplorerBackend::clearError()
{
    setError(QString());
}

void ExplorerBackend::clearClipboard()
{
    if (m_clipboard.isEmpty() && !m_clipboardCut) {
        return;
    }
    m_clipboard.clear();
    m_clipboardCut = false;
    emit clipboardChanged();
}

// ---------------------------------------------------------- entry mapping ---

void ExplorerBackend::appendEntry(const KFileItem &item, const QUrl &baseUrl, const QString &location, bool isSearchResult)
{
    ExplorerEntry entry;
    entry.name = item.name();
    QUrl url = item.url();
    if (!url.isValid() || url.scheme().isEmpty()) {
        url = childUrl(baseUrl, entry.name);
    }
    if (isSearchResult) {
        // Recursive listings report names relative to the searched folder
        // (e.g. "Documents/Projects/plan.txt"); search results show the file
        // name with its parent folder as the location instead.
        const QString fileName = url.fileName();
        if (!fileName.isEmpty()) {
            entry.name = fileName;
        }
    }
    if (entry.name.isEmpty() || entry.name == QLatin1String(".") || entry.name == QLatin1String("..")) {
        return; // never show dot entries, even if a listing worker emits them
    }
    entry.url = url.toString();
    entry.mimeType = item.mimetype();
    entry.mimeComment = item.mimeComment();
    entry.iconName = item.iconName();
    entry.isDir = item.isDir();
    entry.isLink = item.isLink();
    entry.isHidden = item.isHidden();
    entry.isLocal = item.isLocalFile();
    entry.isReadable = item.isReadable();
    entry.isWritable = item.isWritable();
    entry.isExecutable = item.isExecutable();
    entry.size = static_cast<qint64>(item.size());
    entry.modified = item.time(KFileItem::ModificationTime);
    entry.modifiedText = entry.modified.isValid() ? QLocale::system().toString(entry.modified, QLocale::ShortFormat) : QString();
    entry.permissionsText = formatPermissions(static_cast<unsigned int>(item.permissions()));
    entry.owner = item.user();
    entry.group = item.group();
    entry.targetUrl = entry.isLink ? item.targetUrl().toString() : QString();
    if (entry.isDir) {
        entry.sizeText = QString();
        if (entry.iconName.isEmpty()) {
            entry.iconName = QStringLiteral("folder");
        }
    } else {
        entry.sizeText = QLocale::system().formattedDataSize(entry.size, 1);
        if (entry.iconName.isEmpty()) {
            entry.iconName = QStringLiteral("application-octet-stream");
        }
    }
    entry.isArchive = !entry.isDir && archiveMime(entry.mimeType);
    entry.location = isSearchResult ? friendlyLocation(url) : location;
    m_entries.append(entry);
}

QVariantMap ExplorerBackend::describeEntry(const ExplorerEntry &entry) const
{
    QVariantMap map;
    map.insert(QStringLiteral("name"), entry.name);
    map.insert(QStringLiteral("url"), entry.url);
    map.insert(QStringLiteral("location"), entry.location);
    map.insert(QStringLiteral("icon"), entry.iconName);
    map.insert(QStringLiteral("mimeType"), entry.mimeType);
    map.insert(QStringLiteral("mimeComment"), entry.mimeComment);
    map.insert(QStringLiteral("size"), entry.size);
    map.insert(QStringLiteral("sizeText"), entry.sizeText);
    map.insert(QStringLiteral("modifiedText"), entry.modifiedText);
    map.insert(QStringLiteral("isDir"), entry.isDir);
    map.insert(QStringLiteral("isLink"), entry.isLink);
    map.insert(QStringLiteral("isHidden"), entry.isHidden);
    map.insert(QStringLiteral("isLocal"), entry.isLocal);
    map.insert(QStringLiteral("isArchive"), entry.isArchive);
    map.insert(QStringLiteral("isWritable"), entry.isWritable);
    map.insert(QStringLiteral("isExecutable"), entry.isExecutable);
    map.insert(QStringLiteral("targetUrl"), entry.targetUrl);
    return map;
}

QVariantMap ExplorerBackend::describeProperties(const ExplorerEntry &entry) const
{
    QVariantList rows;
    const auto addRow = [&rows](const QString &label, const QString &value) {
        if (value.isEmpty()) {
            return;
        }
        QVariantMap row;
        row.insert(QStringLiteral("label"), label);
        row.insert(QStringLiteral("value"), value);
        rows.append(row);
    };

    addRow(tr("Name"), entry.name);
    QString type = entry.mimeComment;
    if (!entry.mimeType.isEmpty()) {
        type = type.isEmpty() ? entry.mimeType : QStringLiteral("%1 (%2)").arg(type, entry.mimeType);
    }
    if (!type.isEmpty()) {
        addRow(tr("Type"), type);
    }
    addRow(tr("Location"), entry.location.isEmpty() ? friendlyLocation(QUrl(entry.url)) : entry.location);
    if (entry.isDir) {
        addRow(tr("Size"), tr("Folder"));
    } else {
        addRow(tr("Size"), QStringLiteral("%1 (%2 bytes)").arg(entry.sizeText).arg(entry.size));
    }
    addRow(tr("Modified"), entry.modifiedText);
    if (!entry.permissionsText.isEmpty()) {
        addRow(tr("Permissions"), entry.permissionsText);
    }
    if (!entry.owner.isEmpty()) {
        addRow(tr("Owner"), entry.group.isEmpty() ? entry.owner : QStringLiteral("%1 · %2").arg(entry.owner, entry.group));
    }
    if (entry.isLink) {
        addRow(tr("Link target"), entry.targetUrl);
    }
    addRow(tr("Location URL"), entry.url);
    if (entry.isHidden) {
        addRow(tr("Hidden"), tr("Yes"));
    }

    QVariantMap result;
    result.insert(QStringLiteral("title"), entry.name);
    result.insert(QStringLiteral("rows"), rows);
    return result;
}

const ExplorerEntry *ExplorerBackend::findEntry(const QString &url) const
{
    for (const ExplorerEntry &entry : m_entries) {
        if (entry.url == url) {
            return &entry;
        }
    }
    return nullptr;
}

QString ExplorerBackend::statusForEntries() const
{
    int shown = 0;
    int folders = 0;
    int files = 0;
    for (const ExplorerEntry &entry : m_entries) {
        if (entry.isHidden && !m_showHidden) {
            continue;
        }
        ++shown;
        if (entry.isDir) {
            ++folders;
        } else {
            ++files;
        }
    }
    if (isSearchUrl(m_currentUrl)) {
        return shown == 1 ? tr("1 result for “%1”").arg(m_searchQuery)
                          : tr("%1 results for “%2”").arg(shown).arg(m_searchQuery);
    }
    if (shown == 1) {
        return tr("1 item");
    }
    return tr("%1 items · %2 folders · %3 files").arg(shown).arg(folders).arg(files);
}

void ExplorerBackend::sortAndPublishEntries()
{
    std::sort(m_entries.begin(), m_entries.end(), [](const ExplorerEntry &a, const ExplorerEntry &b) {
        if (a.isDir != b.isDir) {
            return a.isDir;
        }
        const int byName = QString::localeAwareCompare(a.name.toLower(), b.name.toLower());
        return byName != 0 ? byName < 0 : a.name < b.name;
    });
    emit entriesChanged();
}

// -------------------------------------------------------------- navigation ---

void ExplorerBackend::rebuildBreadcrumbs()
{
    QVariantList crumbs;
    const auto buildFor = [&crumbs](const QUrl &url) {
        const QStringList parts = url.path().split(QLatin1Char('/'), Qt::SkipEmptyParts);
        if (url.isLocalFile() || url.scheme().isEmpty()) {
            QVariantMap root;
            root.insert(QStringLiteral("text"), QStringLiteral("/"));
            root.insert(QStringLiteral("url"), QStringLiteral("file:///"));
            crumbs.append(root);
            QUrl current(QStringLiteral("file:///"));
            for (const QString &part : parts) {
                QString path = current.path();
                if (!path.endsWith(QLatin1Char('/'))) {
                    path += QLatin1Char('/');
                }
                path += part;
                current.setPath(path);
                QVariantMap crumb;
                crumb.insert(QStringLiteral("text"), part);
                crumb.insert(QStringLiteral("url"), current.toString());
                crumbs.append(crumb);
            }
            return;
        }
        QUrl current = url;
        current.setPath(QStringLiteral("/"));
        current.setQuery(QString());
        current.setFragment(QString());
        QVariantMap root;
        root.insert(QStringLiteral("text"), QStringLiteral("%1://%2").arg(url.scheme(), url.authority()));
        root.insert(QStringLiteral("url"), current.toString());
        crumbs.append(root);
        for (const QString &part : parts) {
            QString path = current.path();
            if (!path.endsWith(QLatin1Char('/'))) {
                path += QLatin1Char('/');
            }
            path += part;
            current.setPath(path);
            QVariantMap crumb;
            crumb.insert(QStringLiteral("text"), part);
            crumb.insert(QStringLiteral("url"), current.toString());
            crumbs.append(crumb);
        }
    };

    if (isSearchUrl(m_currentUrl)) {
        if (m_searchOrigin.isValid()) {
            buildFor(m_searchOrigin);
        }
        QVariantMap searchCrumb;
        searchCrumb.insert(QStringLiteral("text"), tr("Search: %1").arg(m_searchQuery));
        searchCrumb.insert(QStringLiteral("url"), m_currentUrl.toString());
        crumbs.append(searchCrumb);
    } else if (m_currentUrl.isValid()) {
        buildFor(m_currentUrl);
    }

    m_breadcrumbs = crumbs;
    emit locationChanged();
}

void ExplorerBackend::navigateTo(const QUrl &url, bool recordHistory)
{
    if (!url.isValid() || url.scheme().isEmpty()) {
        setError(tr("“%1” is not a valid location.").arg(url.toString()));
        return;
    }
    if (recordHistory && m_currentUrl.isValid() && m_currentUrl != url) {
        m_back.append(m_currentUrl);
        m_forward.clear();
        emit historyChanged();
    }
    if (isSearchUrl(url)) {
        if (!isSearchUrl(m_currentUrl)) {
            m_searchOrigin = m_currentUrl;
        }
        m_searchQuery = searchTitle(url);
    } else {
        m_searchQuery.clear();
    }

    if (m_listJob) {
        m_listJob->kill();
        m_listJob = nullptr;
    }
    if (m_recursiveJob) {
        m_recursiveJob->kill();
        m_recursiveJob = nullptr;
    }

    m_currentUrl = url;
    m_fallbackSearch = false;
    m_entries.clear();
    emit entriesChanged();
    rebuildBreadcrumbs();
    clearError();
    setStatus(tr("Loading…"));
    setLoading(true);
    startListing(url);
}

void ExplorerBackend::openUrl(const QString &url)
{
    const QUrl parsed = normaliseInput(url);
    if (!parsed.isValid() || parsed.scheme().isEmpty()) {
        setError(tr("“%1” is not a valid location.").arg(url));
        return;
    }
    navigateTo(parsed, true);
}

void ExplorerBackend::openEntry(const QString &url, bool isDir)
{
    if (isDir) {
        const QUrl target = QUrl(url);
        if (target.isValid() && !target.scheme().isEmpty()) {
            navigateTo(target, true);
        }
        return;
    }
    const QUrl target = QUrl(url);
    if (!target.isValid() || target.scheme().isEmpty()) {
        setError(tr("Cannot open “%1”: invalid location.").arg(url));
        return;
    }
    auto *job = new KIO::OpenUrlJob(target, this);
    job->setRunExecutables(false);
    job->setShowOpenOrExecuteDialog(false);
    const QString name = target.fileName().isEmpty() ? target.toDisplayString() : target.fileName();
    connect(job, &KJob::result, this, [this, job, name](KJob *) {
        if (job->error() != 0 && job->error() != KJob::KilledJobError) {
            setError(tr("Could not open “%1”: %2").arg(name, job->errorText()));
        }
        job->deleteLater();
    });
    job->start();
}

void ExplorerBackend::openContainingFolder(const QString &url)
{
    const QUrl target(url);
    if (!target.isValid() || target.scheme().isEmpty() || isSearchUrl(target)) {
        const QString message = tr("Cannot open the containing folder for this item.");
        setError(message);
        return;
    }
    navigateTo(parentUrl(target), true);
}

void ExplorerBackend::up()
{
    if (!canGoUp()) {
        return;
    }
    navigateTo(parentUrl(m_currentUrl), true);
}

void ExplorerBackend::back()
{
    if (m_back.isEmpty()) {
        return;
    }
    const QUrl target = m_back.takeLast();
    if (m_currentUrl.isValid()) {
        m_forward.prepend(m_currentUrl);
    }
    emit historyChanged();
    navigateTo(target, false);
}

void ExplorerBackend::forward()
{
    if (m_forward.isEmpty()) {
        return;
    }
    const QUrl target = m_forward.takeFirst();
    if (m_currentUrl.isValid()) {
        m_back.append(m_currentUrl);
    }
    emit historyChanged();
    navigateTo(target, false);
}

void ExplorerBackend::refresh()
{
    if (!m_currentUrl.isValid() || m_loading) {
        return;
    }
    refreshAfterOperation();
}

void ExplorerBackend::goHome()
{
    navigateTo(QUrl::fromLocalFile(QDir::homePath()), true);
}

void ExplorerBackend::refreshAfterOperation()
{
    if (!m_currentUrl.isValid()) {
        return;
    }
    if (m_listJob) {
        m_listJob->kill();
        m_listJob = nullptr;
    }
    if (m_recursiveJob) {
        m_recursiveJob->kill();
        m_recursiveJob = nullptr;
    }
    m_fallbackSearch = false;
    m_entries.clear();
    emit entriesChanged();
    setLoading(true);
    startListing(m_currentUrl);
}

// ---------------------------------------------------------------- listing ---

void ExplorerBackend::startListing(const QUrl &url)
{
    if (m_recursiveJob) {
        m_recursiveJob->kill();
        m_recursiveJob = nullptr;
    }
    m_pendingUrl = url;
    m_listingSearch = isSearchUrl(url);
    KIO::ListJob *job = KIO::listDir(url, KIO::HideProgressInfo,
                                     KIO::ListJob::ListFlag::IncludeHidden | KIO::ListJob::ListFlag::ExcludeDotAndDotDot);
    m_listJob = job;
    connect(job, &KIO::ListJob::entries, this, [this, job](KIO::Job *, const KIO::UDSEntryList &list) {
        if (job != m_listJob) {
            return;
        }
        for (const KIO::UDSEntry &uds : list) {
            // The listing URL is the containing directory; KFileItem derives
            // each child's URL from the entry (see KDirLister's usage).
            KFileItem item(uds, m_pendingUrl, false, true);
            if (item.name().isEmpty()) {
                continue;
            }
            appendEntry(item, m_pendingUrl, QString(), m_listingSearch);
        }
    });
    connect(job, &KJob::result, this, [this, job](KJob *) {
        if (job == m_listJob) {
            finishListing(job);
        }
        job->deleteLater();
    });
    job->start();
}

void ExplorerBackend::finishListing(KIO::ListJob *job)
{
    m_listJob = nullptr;
    const int error = job->error();

    if (m_listingSearch && m_entries.isEmpty() && !m_fallbackSearch && m_searchOrigin.isValid() && m_searchOrigin.isLocalFile()) {
        // Baloo gave no answer (index not ready, indexer disabled or an
        // unsupported query): fall back to a bounded recursive filename scan.
        clearError();
        startRecursiveSearch(m_searchOrigin, m_searchQuery);
        return;
    }

    if (error != 0 && error != KJob::KilledJobError) {
        m_entries.clear();
        emit entriesChanged();
        const QString where = displayUrl();
        switch (error) {
        case KIO::ERR_ACCESS_DENIED:
        case KIO::ERR_CANNOT_ENTER_DIRECTORY:
        case KIO::ERR_CANNOT_READ:
        case KIO::ERR_CANNOT_OPEN_FOR_READING:
        case KIO::ERR_WRITE_ACCESS_DENIED:
            setError(tr("Permission denied: you cannot open “%1”.").arg(where));
            break;
        case KIO::ERR_DOES_NOT_EXIST:
            setError(tr("“%1” does not exist.").arg(where));
            break;
        case KIO::ERR_UNSUPPORTED_PROTOCOL:
        case KIO::ERR_NO_SOURCE_PROTOCOL:
            setError(tr("The location “%1” is not supported. Is the matching KIO worker installed?").arg(where));
            break;
        case KIO::ERR_WORKER_DIED:
            setError(tr("The service for “%1” stopped unexpectedly: %2").arg(where, job->errorText()));
            break;
        case KIO::ERR_CANNOT_CONNECT:
        case KIO::ERR_CONNECTION_BROKEN:
        case KIO::ERR_UNKNOWN_HOST:
        case KIO::ERR_SERVER_TIMEOUT:
        case KIO::ERR_SERVICE_NOT_AVAILABLE:
            setError(tr("Could not connect to “%1”: %2").arg(where, job->errorText()));
            break;
        default:
            setError(tr("Could not open “%1”: %2").arg(where, job->errorText()));
            break;
        }
        setStatus(tr("Unable to load this location"));
        setLoading(false);
        emit scanFinished();
        return;
    }

    m_fallbackSearch = false;
    sortAndPublishEntries();
    setStatus(statusForEntries());
    setLoading(false);
    emit scanFinished();
}

void ExplorerBackend::search(const QString &query)
{
    const QString needle = query.trimmed();
    if (needle.isEmpty()) {
        return;
    }
    const QUrl origin = isSearchUrl(m_currentUrl) ? m_searchOrigin : m_currentUrl;
    if (!origin.isValid() || !origin.isLocalFile()) {
        setError(tr("Search is available in local folders only."));
        return;
    }
    m_searchOrigin = origin;

    Baloo::Query balooQuery;
    balooQuery.setSearchString(needle);
    balooQuery.setType(QStringLiteral("File"));
    balooQuery.setLimit(300);
    const QString localPath = origin.toLocalFile();
    if (!localPath.isEmpty()) {
        balooQuery.setIncludeFolder(localPath);
    }
    const QUrl searchUrl = balooQuery.toSearchUrl(needle);
    // openUrl()/normaliseInput() would keep the baloosearch scheme; navigate directly.
    navigateTo(searchUrl, true);
}

void ExplorerBackend::startRecursiveSearch(const QUrl &origin, const QString &query)
{
    if (m_recursiveJob) {
        m_recursiveJob->kill();
        m_recursiveJob = nullptr;
    }
    m_fallbackSearch = true;
    m_entries.clear();
    emit entriesChanged();
    setStatus(tr("Searching filenames in this folder…"));
    setLoading(true);

    KIO::ListJob *job = KIO::listRecursive(origin, KIO::HideProgressInfo, KIO::ListJob::ListFlag::ExcludeDotAndDotDot);
    m_recursiveJob = job;
    connect(job, &KIO::ListJob::entries, this, [this, job, query](KIO::Job *, const KIO::UDSEntryList &list) {
        if (job != m_recursiveJob) {
            return;
        }
        for (const KIO::UDSEntry &uds : list) {
            // Recursive listings return full URLs in each UDSEntry; passing the
            // origin as the containing directory keeps KFileItem::url() correct.
            KFileItem item(uds, m_searchOrigin, false, true);
            if (item.name().isEmpty() || !item.name().contains(query, Qt::CaseInsensitive)) {
                continue;
            }
            appendEntry(item, m_searchOrigin, QString(), true);
            if (m_entries.size() >= 300) {
                job->kill();
                break;
            }
        }
    });
    connect(job, &KJob::result, this, [this, job, origin, query](KJob *) {
        if (job == m_recursiveJob) {
            finishRecursiveSearch(job, origin, query);
        }
        job->deleteLater();
    });
    job->start();
}

void ExplorerBackend::finishRecursiveSearch(KIO::ListJob *job, const QUrl &origin, const QString &query)
{
    Q_UNUSED(origin);
    Q_UNUSED(query);
    m_recursiveJob = nullptr;
    const int error = job->error();
    if (error != 0 && error != KJob::KilledJobError && m_entries.isEmpty()) {
        setError(tr("Search failed: %1").arg(job->errorText()));
        setStatus(tr("Unable to search this folder"));
        setLoading(false);
        emit scanFinished();
        return;
    }
    sortAndPublishEntries();
    setStatus(statusForEntries());
    setLoading(false);
    emit scanFinished();
}

// ------------------------------------------------------------- properties ---

QVariantMap ExplorerBackend::properties(const QString &url)
{
    const ExplorerEntry *entry = findEntry(url);
    if (entry == nullptr) {
        return {};
    }
    return describeProperties(*entry);
}

// ------------------------------------------------------------- operations ---

void ExplorerBackend::watchOperation(KJob *job, const QString &failurePrefix, const QString &successMessage, bool clearClipboardOnSuccess)
{
    connect(job, &KJob::result, this, [this, job, failurePrefix, successMessage, clearClipboardOnSuccess](KJob *) {
        const bool ok = job->error() == 0;
        if (!ok) {
            const QString message = QStringLiteral("%1: %2").arg(failurePrefix, job->errorText());
            setError(message);
            emit operationFinished(false, message);
        } else {
            clearError();
            if (clearClipboardOnSuccess && m_clipboardCut) {
                m_clipboard.clear();
                m_clipboardCut = false;
                emit clipboardChanged();
            }
            setStatus(successMessage);
            refreshAfterOperation();
            emit operationFinished(true, successMessage);
        }
        job->deleteLater();
    });
}

void ExplorerBackend::createFolder(const QString &name)
{
    const QString folderName = name.trimmed();
    if (folderName.isEmpty() || folderName.contains(QLatin1Char('/')) || folderName == QLatin1String(".")
        || folderName == QLatin1String("..")) {
        const QString message = tr("Enter a folder name without “/”.");
        setError(message);
        emit operationFinished(false, message);
        return;
    }
    if (!m_currentUrl.isValid() || isSearchUrl(m_currentUrl)) {
        const QString message = tr("Folders can only be created inside a location, not in search results.");
        setError(message);
        emit operationFinished(false, message);
        return;
    }
    KJob *job = KIO::mkdir(childUrl(m_currentUrl, folderName));
    watchOperation(job, tr("Could not create folder “%1”").arg(folderName), tr("Created folder “%1”").arg(folderName));
}

void ExplorerBackend::renameEntry(const QString &url, const QString &newName)
{
    const QUrl source(url);
    const QString targetName = newName.trimmed();
    if (!source.isValid() || source.scheme().isEmpty() || isSearchUrl(source)) {
        const QString message = tr("This item cannot be renamed here.");
        setError(message);
        emit operationFinished(false, message);
        return;
    }
    if (targetName.isEmpty() || targetName.contains(QLatin1Char('/')) || targetName == QLatin1String(".")
        || targetName == QLatin1String("..")) {
        const QString message = tr("Enter a new name without “/”.");
        setError(message);
        emit operationFinished(false, message);
        return;
    }
    if (targetName == source.fileName()) {
        emit operationFinished(true, tr("Name unchanged"));
        return;
    }
    const QUrl destination = childUrl(parentUrl(source), targetName);
    KJob *job = KIO::rename(source, destination);
    watchOperation(job, tr("Could not rename “%1”").arg(source.fileName()), tr("Renamed to “%1”").arg(targetName));
}

void ExplorerBackend::trashEntries(const QStringList &urls)
{
    QList<QUrl> targets;
    for (const QString &url : urls) {
        const QUrl parsed(url);
        if (parsed.isValid() && !isSearchUrl(parsed)) {
            targets.append(parsed);
        }
    }
    if (targets.isEmpty()) {
        const QString message = tr("Select items to move to Trash.");
        setError(message);
        emit operationFinished(false, message);
        return;
    }
    KJob *job = KIO::trash(targets);
    watchOperation(job, tr("Could not move to Trash"), tr("Moved %1 to Trash").arg(itemCountText(static_cast<int>(targets.size()))));
}

void ExplorerBackend::deleteEntries(const QStringList &urls)
{
    QList<QUrl> targets;
    for (const QString &url : urls) {
        const QUrl parsed(url);
        if (parsed.isValid() && !isSearchUrl(parsed)) {
            targets.append(parsed);
        }
    }
    if (targets.isEmpty()) {
        const QString message = tr("Select items to delete.");
        setError(message);
        emit operationFinished(false, message);
        return;
    }
    KJob *job = KIO::del(targets);
    watchOperation(job, tr("Could not delete"), tr("Deleted %1").arg(itemCountText(static_cast<int>(targets.size()))));
}

void ExplorerBackend::copyEntries(const QStringList &urls)
{
    QStringList filtered;
    for (const QString &url : urls) {
        const QUrl parsed(url);
        if (parsed.isValid() && !isSearchUrl(parsed)) {
            filtered.append(parsed.toString());
        }
    }
    if (filtered.isEmpty()) {
        return;
    }
    m_clipboard = filtered;
    m_clipboardCut = false;
    emit clipboardChanged();
    setStatus(tr("Copied %1").arg(itemCountText(static_cast<int>(filtered.size()))));
}

void ExplorerBackend::cutEntries(const QStringList &urls)
{
    QStringList filtered;
    for (const QString &url : urls) {
        const QUrl parsed(url);
        if (parsed.isValid() && !isSearchUrl(parsed)) {
            filtered.append(parsed.toString());
        }
    }
    if (filtered.isEmpty()) {
        return;
    }
    m_clipboard = filtered;
    m_clipboardCut = true;
    emit clipboardChanged();
    setStatus(tr("Cut %1").arg(itemCountText(static_cast<int>(filtered.size()))));
}

void ExplorerBackend::paste()
{
    if (m_clipboard.isEmpty()) {
        const QString message = tr("The clipboard is empty.");
        setError(message);
        emit operationFinished(false, message);
        return;
    }
    if (!m_currentUrl.isValid() || isSearchUrl(m_currentUrl) || !m_currentUrl.isLocalFile()) {
        const QString message = tr("Paste is only available in local folders.");
        setError(message);
        emit operationFinished(false, message);
        return;
    }
    QList<QUrl> sources;
    for (const QString &url : m_clipboard) {
        sources.append(QUrl(url));
    }
    const int count = static_cast<int>(sources.size());
    if (m_clipboardCut) {
        KJob *job = KIO::move(sources, m_currentUrl);
        watchOperation(job, tr("Could not move items"), tr("Moved %1 here").arg(itemCountText(count)), true);
    } else {
        KJob *job = KIO::copy(sources, m_currentUrl);
        watchOperation(job, tr("Could not paste items"), tr("Pasted %1 here").arg(itemCountText(count)));
    }
}

void ExplorerBackend::openInTerminal()
{
    if (!isLocalFolder() || !m_currentUrl.isLocalFile()) {
        const QString message = tr("A terminal can only be opened in a local folder.");
        setError(message);
        return;
    }
    const QString konsole = QStandardPaths::findExecutable(QStringLiteral("konsole"));
    if (konsole.isEmpty()) {
        const QString message = tr("Konsole is not installed.");
        setError(message);
        return;
    }
    QProcess process;
    process.setProgram(konsole);
    process.setArguments({QStringLiteral("--workdir"), m_currentUrl.toLocalFile()});
    process.setStandardInputFile(QProcess::nullDevice());
    process.setStandardOutputFile(QProcess::nullDevice());
    process.setStandardErrorFile(QProcess::nullDevice());
    qint64 pid = 0;
    if (!process.startDetached(&pid)) {
        setError(tr("Could not start Konsole."));
        return;
    }
    clearError();
}

void ExplorerBackend::activatePlace(const QString &url)
{
    const QUrl target(url);
    for (int row = 0; row < m_placesModel->rowCount(); ++row) {
        const QModelIndex index = m_placesModel->index(row, 0);
        if (m_placesModel->url(index) != target) {
            continue;
        }
        if (m_placesModel->setupNeeded(index)) {
            // Removable volumes and network shares are mounted/set up by Solid
            // (udisks2 etc.); KFilePlacesModel then exposes the accessible URL.
            m_placesModel->requestSetup(index);
            setStatus(tr("Preparing “%1”…").arg(m_placesModel->text(index)));
            return;
        }
        break;
    }
    navigateTo(target, true);
}

void ExplorerBackend::ejectPlace(const QString &url)
{
    const QUrl target(url);
    for (int row = 0; row < m_placesModel->rowCount(); ++row) {
        const QModelIndex index = m_placesModel->index(row, 0);
        if (m_placesModel->url(index) == target) {
            if (m_placesModel->isEjectAllowed(index)) {
                m_placesModel->requestEject(index);
                setStatus(tr("Ejecting “%1”…").arg(m_placesModel->text(index)));
            }
            return;
        }
    }
}

// ----------------------------------------------------------------- places ---

void ExplorerBackend::rebuildPlaces()
{
    if (m_placesModel == nullptr) {
        return;
    }
    QVariantList list;
    QString currentGroup;
    for (int row = 0; row < m_placesModel->rowCount(); ++row) {
        const QModelIndex index = m_placesModel->index(row, 0);
        if (m_placesModel->isHidden(index)) {
            continue;
        }
        const QUrl url = m_placesModel->url(index);
        if (!url.isValid() || url.isEmpty()) {
            continue;
        }
        const QString group = placeGroupLabel(m_placesModel->groupType(index));
        if (group != currentGroup) {
            QVariantMap heading;
            heading.insert(QStringLiteral("kind"), QStringLiteral("group"));
            heading.insert(QStringLiteral("text"), group);
            list.append(heading);
            currentGroup = group;
        }
        QString iconName = m_placesModel->data(index, KFilePlacesModel::IconNameRole).toString();
        if (iconName.isEmpty()) {
            iconName = m_placesModel->isDevice(index) ? QStringLiteral("drive-harddisk") : QStringLiteral("folder");
        }
        QString text = m_placesModel->text(index).trimmed();
        if (text.isEmpty()) {
            // Some pseudo places (for example the bare root filesystem) have no
            // label; use the URL's last path component and drop unlabelled entries.
            text = url.fileName();
        }
        if (text.isEmpty()) {
            continue;
        }
        QVariantMap place;
        place.insert(QStringLiteral("kind"), QStringLiteral("place"));
        place.insert(QStringLiteral("text"), text);
        place.insert(QStringLiteral("url"), url.toString());
        place.insert(QStringLiteral("icon"), iconName);
        place.insert(QStringLiteral("isDevice"), m_placesModel->isDevice(index));
        place.insert(QStringLiteral("ejectable"), m_placesModel->isEjectAllowed(index));
        place.insert(QStringLiteral("setupNeeded"), m_placesModel->setupNeeded(index));
        list.append(place);
    }
    m_places = list;
    emit placesChanged();
}
