#include "explorerbackend.hpp"

#include <QCoreApplication>
#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QFileInfo>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QTest>
#include <QUrl>

namespace
{
bool writeFile(const QString &path, const QByteArray &contents)
{
    QDir().mkpath(QFileInfo(path).absolutePath());
    QFile file(path);
    if (!file.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        return false;
    }
    file.write(contents);
    file.close();
    return true;
}

bool waitIdle(ExplorerBackend &backend, int timeoutMs = 20000)
{
    QElapsedTimer timer;
    timer.start();
    int quiet = 0;
    while (timer.elapsed() < timeoutMs) {
        QCoreApplication::processEvents(QEventLoop::AllEvents, 50);
        if (!backend.isLoading()) {
            if (++quiet >= 4) {
                return true;
            }
        } else {
            quiet = 0;
        }
        QTest::qWait(25);
    }
    return false;
}

bool waitForOperation(ExplorerBackend &backend, QSignalSpy &spy, int timeoutMs = 20000)
{
    QElapsedTimer timer;
    timer.start();
    while (spy.isEmpty() && timer.elapsed() < timeoutMs) {
        QCoreApplication::processEvents(QEventLoop::AllEvents, 50);
        QTest::qWait(25);
    }
    if (spy.isEmpty()) {
        return false;
    }
    const bool lastOk = spy.last().at(0).toBool();
    return lastOk && waitIdle(backend, timeoutMs);
}

const ExplorerEntry *findByName(const QList<ExplorerEntry> &entries, const QString &name)
{
    for (const ExplorerEntry &entry : entries) {
        if (entry.name == name) {
            return &entry;
        }
    }
    return nullptr;
}

QVariantMap findMapByName(const QVariantList &entries, const QString &name)
{
    for (const QVariant &value : entries) {
        const QVariantMap map = value.toMap();
        if (map.value(QStringLiteral("name")).toString() == name) {
            return map;
        }
    }
    return {};
}
} // namespace

class ExplorerBackendTest final : public QObject
{
    Q_OBJECT

private slots:
    void initTestCase();
    void cleanupTestCase();

    void listsHomeFolderAndHiddenFiles();
    void navigatesBuildsHistoryAndReportsErrors();
    void classifiesArchivesAndTypes();
    void createsRenamesCopiesAndDeletes();
    void describesProperties();
    void searchFallsBackToRecursiveScan();
    void placesExposeHome();
    void rejectsInvalidInputAndRemoteOperations();

private:
    QString home() const;
    QString path(const QString &relative) const;

    QTemporaryDir m_sandbox;
    QString m_home;
};

QString ExplorerBackendTest::home() const
{
    return m_home;
}

QString ExplorerBackendTest::path(const QString &relative) const
{
    return m_home + QLatin1Char('/') + relative;
}

void ExplorerBackendTest::initTestCase()
{
    QVERIFY(m_sandbox.isValid());
    m_home = m_sandbox.path() + QStringLiteral("/home/mzansi");
    QDir().mkpath(m_home);
    qputenv("HOME", m_home.toUtf8());
    qputenv("XDG_CONFIG_HOME", (m_sandbox.path() + QStringLiteral("/config")).toUtf8());
    qputenv("XDG_CACHE_HOME", (m_sandbox.path() + QStringLiteral("/cache")).toUtf8());
    qputenv("XDG_DATA_HOME", (m_sandbox.path() + QStringLiteral("/data")).toUtf8());
    qputenv("XDG_RUNTIME_DIR", (m_sandbox.path() + QStringLiteral("/run")).toUtf8());
    QDir().mkpath(m_sandbox.path() + QStringLiteral("/run"));
    QFile::setPermissions(m_sandbox.path() + QStringLiteral("/run"),
                          QFileDevice::ReadOwner | QFileDevice::WriteOwner | QFileDevice::ExeOwner);

    QVERIFY(writeFile(path(QStringLiteral("Documents/notes.txt")), QByteArrayLiteral("hello mzansi\n")));
    QVERIFY(writeFile(path(QStringLiteral("Documents/Projects/plan.txt")), QByteArrayLiteral("milestone plan\n")));
    QVERIFY(writeFile(path(QStringLiteral("Documents/budget.csv")), QByteArrayLiteral("item,amount\n")));
    QVERIFY(writeFile(path(QStringLiteral("Pictures/logo.png")), QByteArrayLiteral("\x89PNG\r\n\x1a\n fake")));
    QVERIFY(writeFile(path(QStringLiteral("Downloads/release.zip")), QByteArrayLiteral("PK\x03\x04 fake zip")));
    QVERIFY(writeFile(path(QStringLiteral("Downloads/backup.tar.gz")), QByteArrayLiteral("\x1f\x8b fake")));
    QVERIFY(writeFile(path(QStringLiteral("Music/song.mp3")), QByteArrayLiteral("ID3 fake")));
    QVERIFY(writeFile(path(QStringLiteral("Videos/clip.mp4")), QByteArrayLiteral("fake")));
    QVERIFY(writeFile(path(QStringLiteral("Desktop/launch.desktop")), QByteArrayLiteral("[Desktop Entry]\nType=Application\nName=Test\nExec=/bin/true\n")));
    QVERIFY(writeFile(path(QStringLiteral(".hidden.txt")), QByteArrayLiteral("hidden\n")));
    QVERIFY(writeFile(path(QStringLiteral("Documents/.secret.txt")), QByteArrayLiteral("secret\n")));
}

void ExplorerBackendTest::cleanupTestCase()
{
    qunsetenv("HOME");
}

void ExplorerBackendTest::listsHomeFolderAndHiddenFiles()
{
    ExplorerBackend backend;
    QCOMPARE(backend.currentUrl(), QUrl::fromLocalFile(home()).toString());
    QVERIFY(waitIdle(backend));
    QVERIFY2(backend.errorMessage().isEmpty(), qPrintable(backend.errorMessage()));
    QVERIFY(!backend.loading());
    QVERIFY(!backend.isSearch());
    QVERIFY(backend.isLocalFolder());
    QVERIFY(!backend.canGoBack());
    // The sandbox home lives below /tmp, so it can go up until the filesystem root.
    QVERIFY(backend.canGoUp());
    backend.openUrl(QStringLiteral("file:///"));
    QVERIFY(waitIdle(backend));
    QVERIFY(!backend.canGoUp());
    backend.goHome();
    QVERIFY(waitIdle(backend));
    QVERIFY(backend.canGoBack()); // goHome() navigation is recorded in history

    const QList<ExplorerEntry> entries = backend.entryList();
    const QStringList expectedDirs = {
        QStringLiteral("Desktop"), QStringLiteral("Documents"), QStringLiteral("Downloads"),
        QStringLiteral("Music"), QStringLiteral("Pictures"), QStringLiteral("Videos"),
    };
    for (const QString &dir : expectedDirs) {
        const ExplorerEntry *entry = findByName(entries, dir);
        QVERIFY2(entry != nullptr, qPrintable(dir));
        QVERIFY(entry->isDir);
        QVERIFY(entry->isLocal);
        QVERIFY(entry->url.endsWith(QLatin1Char('/') + dir));
    }
    // Hidden files are listed by KIO but filtered out of the QML model by default.
    QVERIFY(findByName(entries, QStringLiteral(".hidden.txt")) != nullptr);
    QVERIFY(findMapByName(backend.entries(), QStringLiteral(".hidden.txt")).isEmpty());
    backend.setShowHidden(true);
    const QVariantMap hidden = findMapByName(backend.entries(), QStringLiteral(".hidden.txt"));
    QVERIFY(!hidden.isEmpty());
    QCOMPARE(hidden.value(QStringLiteral("isHidden")).toBool(), true);
    QCOMPARE(hidden.value(QStringLiteral("isDir")).toBool(), false);
    QVERIFY(!hidden.value(QStringLiteral("sizeText")).toString().isEmpty());
    backend.setShowHidden(false);
    QVERIFY(findMapByName(backend.entries(), QStringLiteral(".hidden.txt")).isEmpty());

    // Folders sort before files.
    int firstFile = -1;
    int lastDir = -1;
    for (int i = 0; i < entries.size(); ++i) {
        if (entries.at(i).isDir) {
            lastDir = i;
        } else if (firstFile < 0) {
            firstFile = i;
        }
    }
    QVERIFY(firstFile < 0 || lastDir < firstFile);
    QVERIFY(backend.statusMessage().contains(QStringLiteral("items")));
    QVERIFY(!backend.breadcrumbs().isEmpty());
    QCOMPARE(backend.breadcrumbs().constLast().toMap().value(QStringLiteral("url")).toString(),
             QUrl::fromLocalFile(home()).toString());
}

void ExplorerBackendTest::navigatesBuildsHistoryAndReportsErrors()
{
    ExplorerBackend backend;
    QVERIFY(waitIdle(backend));

    backend.openUrl(path(QStringLiteral("Documents")));
    QVERIFY(waitIdle(backend));
    QVERIFY(backend.canGoUp());
    QVERIFY(backend.canGoBack());
    QVERIFY(!backend.canGoForward());
    QVERIFY(findMapByName(backend.entries(), QStringLiteral("notes.txt")).size() > 0);
    // "/" + each component of the absolute Documents path
    const int expectedCrumbs = QStringList(QDir(path(QStringLiteral("Documents"))).absolutePath().split(QLatin1Char('/'), Qt::SkipEmptyParts)).size() + 1;
    QCOMPARE(backend.breadcrumbs().size(), expectedCrumbs);
    QCOMPARE(backend.breadcrumbs().constLast().toMap().value(QStringLiteral("text")).toString(), QStringLiteral("Documents"));

    backend.back();
    QCOMPARE(backend.currentUrl(), QUrl::fromLocalFile(home()).toString());
    QVERIFY(waitIdle(backend));
    QVERIFY(backend.canGoForward());
    backend.forward();
    QCOMPARE(backend.currentUrl(), QUrl::fromLocalFile(path(QStringLiteral("Documents"))).toString());
    QVERIFY(waitIdle(backend));
    backend.up();
    QCOMPARE(backend.currentUrl(), QUrl::fromLocalFile(home()).toString());
    QVERIFY(waitIdle(backend));

    // Tilde expansion through the typed-location path.
    backend.openUrl(QStringLiteral("~/Pictures"));
    QCOMPARE(backend.currentUrl(), QUrl::fromLocalFile(path(QStringLiteral("Pictures"))).toString());
    QVERIFY(waitIdle(backend));
    QVERIFY(findMapByName(backend.entries(), QStringLiteral("logo.png")).size() > 0);

    // Nonexistent path: honest error, empty listing.
    backend.openUrl(path(QStringLiteral("NoSuchFolder")));
    QVERIFY(waitIdle(backend));
    QVERIFY(backend.loading() == false);
    QVERIFY(backend.entries().isEmpty());
    QVERIFY2(backend.errorMessage().contains(QStringLiteral("does not exist")), qPrintable(backend.errorMessage()));
    backend.clearError();
    QVERIFY(backend.errorMessage().isEmpty());

    // Unsupported protocol.
    backend.openUrl(QStringLiteral("mzansi-nosuchscheme://host/share"));
    QVERIFY(waitIdle(backend));
    QVERIFY(backend.entries().isEmpty());
    QVERIFY2(!backend.errorMessage().isEmpty(), "expected an error for an unsupported protocol");
    QVERIFY(backend.errorMessage().contains(QStringLiteral("not supported"), Qt::CaseInsensitive)
            || backend.errorMessage().contains(QStringLiteral("Could not open"), Qt::CaseInsensitive));

    // Recovering to a valid folder clears the error.
    backend.goHome();
    QVERIFY(waitIdle(backend));
    QVERIFY(backend.errorMessage().isEmpty());
    QVERIFY(!backend.entries().isEmpty());
}

void ExplorerBackendTest::classifiesArchivesAndTypes()
{
    ExplorerBackend backend;
    QVERIFY(waitIdle(backend));
    backend.openUrl(path(QStringLiteral("Downloads")));
    QVERIFY(waitIdle(backend));

    const QList<ExplorerEntry> entries = backend.entryList();
    const ExplorerEntry *zip = findByName(entries, QStringLiteral("release.zip"));
    QVERIFY(zip != nullptr);
    QVERIFY(zip->isArchive);
    QVERIFY(zip->mimeType.contains(QStringLiteral("zip")));
    QVERIFY(!zip->mimeComment.isEmpty());
    const ExplorerEntry *tar = findByName(entries, QStringLiteral("backup.tar.gz"));
    QVERIFY(tar != nullptr);
    QVERIFY(tar->isArchive);

    backend.openUrl(path(QStringLiteral("Documents")));
    QVERIFY(waitIdle(backend));
    const ExplorerEntry *notes = findByName(backend.entryList(), QStringLiteral("notes.txt"));
    QVERIFY(notes != nullptr);
    QVERIFY(!notes->isArchive);
    QVERIFY(notes->mimeType.startsWith(QStringLiteral("text/")));
    QCOMPARE(notes->size, static_cast<qint64>(13));
    QCOMPARE(notes->permissionsText.size(), 9);
    QVERIFY(notes->permissionsText.startsWith(QLatin1Char('r')));
    QVERIFY(!notes->owner.isEmpty());
    QVERIFY(notes->modified.isValid());
    QVERIFY(!notes->modifiedText.isEmpty());
}

void ExplorerBackendTest::createsRenamesCopiesAndDeletes()
{
    ExplorerBackend backend;
    QVERIFY(waitIdle(backend));
    backend.openUrl(path(QStringLiteral("Documents")));
    QVERIFY(waitIdle(backend));
    QSignalSpy opSpy(&backend, &ExplorerBackend::operationFinished);

    // New folder
    backend.createFolder(QStringLiteral("New Folder"));
    QVERIFY(waitForOperation(backend, opSpy));
    QVERIFY(!opSpy.isEmpty());
    QVERIFY(findMapByName(backend.entries(), QStringLiteral("New Folder")).size() > 0);
    const QString folderUrl = QUrl::fromLocalFile(path(QStringLiteral("Documents/New Folder"))).toString();
    QVERIFY(QFileInfo::exists(path(QStringLiteral("Documents/New Folder"))));

    // Duplicate folder fails honestly and keeps the error message.
    opSpy.clear();
    backend.createFolder(QStringLiteral("New Folder"));
    QVERIFY(waitForOperation(backend, opSpy) == false);
    QVERIFY(!backend.errorMessage().isEmpty());
    backend.clearError();

    // Invalid names are rejected without touching the filesystem.
    opSpy.clear();
    backend.createFolder(QStringLiteral("bad/name"));
    QVERIFY(waitForOperation(backend, opSpy) == false);
    QVERIFY(backend.errorMessage().contains(QStringLiteral("without")));
    opSpy.clear();
    backend.renameEntry(folderUrl, QStringLiteral("bad/name"));
    QVERIFY(waitForOperation(backend, opSpy) == false);
    backend.clearError();

    // Rename
    opSpy.clear();
    backend.renameEntry(folderUrl, QStringLiteral("Renamed Folder"));
    QVERIFY(waitForOperation(backend, opSpy));
    QVERIFY(QFileInfo::exists(path(QStringLiteral("Documents/Renamed Folder"))));
    QVERIFY(!QFileInfo::exists(path(QStringLiteral("Documents/New Folder"))));
    const QString renamedUrl = QUrl::fromLocalFile(path(QStringLiteral("Documents/Renamed Folder"))).toString();
    QVERIFY(findMapByName(backend.entries(), QStringLiteral("Renamed Folder")).size() > 0);

    // Copy -> paste into the renamed folder
    const QUrl notesUrl = QUrl::fromLocalFile(path(QStringLiteral("Documents/notes.txt")));
    backend.copyEntries({notesUrl.toString()});
    QVERIFY(backend.hasClipboard());
    QCOMPARE(backend.clipboardCount(), 1);
    QVERIFY(!backend.clipboardIsCut());
    backend.openEntry(renamedUrl, true); // same as clicking the folder
    QVERIFY(waitIdle(backend));
    opSpy.clear();
    backend.paste();
    QVERIFY(waitForOperation(backend, opSpy));
    QVERIFY(QFileInfo::exists(path(QStringLiteral("Documents/Renamed Folder/notes.txt"))));
    QVERIFY(QFileInfo::exists(path(QStringLiteral("Documents/notes.txt"))));
    QVERIFY(backend.hasClipboard());
    QVERIFY(findMapByName(backend.entries(), QStringLiteral("notes.txt")).size() > 0);

    // Cut -> paste moves the file and clears the cut clipboard
    backend.up();
    QVERIFY(waitIdle(backend));
    backend.cutEntries({notesUrl.toString()});
    QVERIFY(backend.clipboardIsCut());
    // Remove the copied duplicate first so the move does not collide.
    const QUrl duplicateUrl = QUrl::fromLocalFile(path(QStringLiteral("Documents/Renamed Folder/notes.txt")));
    opSpy.clear();
    backend.deleteEntries({duplicateUrl.toString()});
    QVERIFY(waitForOperation(backend, opSpy));
    QVERIFY(!QFileInfo::exists(path(QStringLiteral("Documents/Renamed Folder/notes.txt"))));
    backend.openEntry(renamedUrl, true);
    QVERIFY(waitIdle(backend));
    opSpy.clear();
    backend.paste();
    QVERIFY(waitForOperation(backend, opSpy));
    QVERIFY(!QFileInfo::exists(path(QStringLiteral("Documents/notes.txt"))));
    QVERIFY(QFileInfo::exists(path(QStringLiteral("Documents/Renamed Folder/notes.txt"))));
    QVERIFY(!backend.hasClipboard());
    QVERIFY(!backend.clipboardIsCut());

    // Move to Trash
    const QUrl movedUrl = QUrl::fromLocalFile(path(QStringLiteral("Documents/Renamed Folder/notes.txt")));
    opSpy.clear();
    backend.trashEntries({movedUrl.toString()});
    QVERIFY(waitForOperation(backend, opSpy));
    QVERIFY(!QFileInfo::exists(path(QStringLiteral("Documents/Renamed Folder/notes.txt"))));
    // KIO places trash under $XDG_DATA_HOME/Trash (set to the sandbox in initTestCase).
    QVERIFY(QDir(m_sandbox.path() + QStringLiteral("/data/Trash/files")).exists());
    QVERIFY(findMapByName(backend.entries(), QStringLiteral("notes.txt")).isEmpty());

    // Copy a fresh file into the folder, then delete it permanently.
    QVERIFY(writeFile(path(QStringLiteral("Documents/Renamed Folder/delete-me.txt")), QByteArrayLiteral("bye\n")));
    backend.refresh();
    QVERIFY(waitIdle(backend));
    QVERIFY(findMapByName(backend.entries(), QStringLiteral("delete-me.txt")).size() > 0);
    const QUrl deleteUrl = QUrl::fromLocalFile(path(QStringLiteral("Documents/Renamed Folder/delete-me.txt")));
    opSpy.clear();
    backend.deleteEntries({deleteUrl.toString()});
    QVERIFY(waitForOperation(backend, opSpy));
    QVERIFY(!QFileInfo::exists(path(QStringLiteral("Documents/Renamed Folder/delete-me.txt"))));
    QVERIFY(findMapByName(backend.entries(), QStringLiteral("delete-me.txt")).isEmpty());
}

void ExplorerBackendTest::describesProperties()
{
    ExplorerBackend backend;
    QVERIFY(waitIdle(backend));
    backend.openUrl(path(QStringLiteral("Documents")));
    QVERIFY(waitIdle(backend));

    // Use a file created for this test: the operations test above moved notes.txt to Trash.
    QVERIFY(writeFile(path(QStringLiteral("Documents/props-sample.txt")), QByteArrayLiteral("hello mzansi\n")));
    backend.refresh();
    QVERIFY(waitIdle(backend));
    const QString sampleUrl = QUrl::fromLocalFile(path(QStringLiteral("Documents/props-sample.txt"))).toString();
    const QVariantMap props = backend.properties(sampleUrl);
    QCOMPARE(props.value(QStringLiteral("title")).toString(), QStringLiteral("props-sample.txt"));
    QMap<QString, QString> rows;
    for (const QVariant &row : props.value(QStringLiteral("rows")).toList()) {
        const QVariantMap map = row.toMap();
        rows.insert(map.value(QStringLiteral("label")).toString(), map.value(QStringLiteral("value")).toString());
    }
    QCOMPARE(rows.value(QStringLiteral("Name")), QStringLiteral("props-sample.txt"));
    QVERIFY(rows.value(QStringLiteral("Type")).contains(QStringLiteral("text")));
    QVERIFY(rows.value(QStringLiteral("Size")).contains(QStringLiteral("13 bytes")));
    QVERIFY(!rows.value(QStringLiteral("Modified")).isEmpty());
    QVERIFY(rows.value(QStringLiteral("Permissions")).startsWith(QLatin1Char('r')));
    QVERIFY(!rows.value(QStringLiteral("Owner")).isEmpty());
    QVERIFY(rows.value(QStringLiteral("Location")).endsWith(QStringLiteral("Documents")));
    QVERIFY(rows.value(QStringLiteral("Location URL")) == sampleUrl);
    // Dot entries must never appear in listings.
    QVERIFY(findByName(backend.entryList(), QStringLiteral(".")) == nullptr);
    QVERIFY(findByName(backend.entryList(), QStringLiteral("..")) == nullptr);

    // Folder properties
    const QString folderUrl = QUrl::fromLocalFile(path(QStringLiteral("Documents/Projects"))).toString();
    const QVariantMap folderProps = backend.properties(folderUrl);
    bool folderSize = false;
    for (const QVariant &row : folderProps.value(QStringLiteral("rows")).toList()) {
        const QVariantMap map = row.toMap();
        if (map.value(QStringLiteral("label")).toString() == QLatin1String("Size")) {
            folderSize = map.value(QStringLiteral("value")).toString() == QLatin1String("Folder");
        }
    }
    QVERIFY(folderSize);
    QVERIFY(backend.properties(QStringLiteral("file:///does/not/exist")).isEmpty());
}

void ExplorerBackendTest::searchFallsBackToRecursiveScan()
{
    ExplorerBackend backend;
    QVERIFY(waitIdle(backend));

    backend.search(QStringLiteral("plan"));
    QVERIFY(waitIdle(backend, 30000));
    QVERIFY(backend.isSearch());
    QCOMPARE(backend.searchQuery(), QStringLiteral("plan"));
    QVERIFY(backend.currentUrl().startsWith(QStringLiteral("baloosearch:")));

    // Whether Baloo returned the answer or the recursive filename scan did,
    // the result must contain Documents/Projects/plan.txt with a parent location.
    QVariantMap hit = findMapByName(backend.entries(), QStringLiteral("plan.txt"));
    QVERIFY2(!hit.isEmpty(), qPrintable(backend.statusMessage()));
    QVERIFY(!hit.value(QStringLiteral("isDir")).toBool());
    QVERIFY(hit.value(QStringLiteral("location")).toString().contains(QStringLiteral("Projects")));
    QVERIFY(hit.value(QStringLiteral("url")).toString().endsWith(QStringLiteral("/Documents/Projects/plan.txt")));
    QVERIFY(backend.statusMessage().contains(QStringLiteral("plan")));
    // Hidden files must not surface in search results.
    QVERIFY(findMapByName(backend.entries(), QStringLiteral(".hidden.txt")).isEmpty());

    // Opening the containing folder from a search result works.
    backend.openContainingFolder(hit.value(QStringLiteral("url")).toString());
    QVERIFY(waitIdle(backend));
    QVERIFY(!backend.isSearch());
    QCOMPARE(backend.currentUrl(), QUrl::fromLocalFile(path(QStringLiteral("Documents/Projects"))).toString());

    // Search with no matches reports an empty result set, not an error.
    backend.search(QStringLiteral("zzz-no-such-file"));
    QVERIFY(waitIdle(backend, 30000));
    QVERIFY(backend.errorMessage().isEmpty());
    QVERIFY(backend.entries().isEmpty());
    QVERIFY(backend.statusMessage().startsWith(QStringLiteral("0 results")));

    // Going back returns to the folder the search started from.
    backend.back();
    QVERIFY(waitIdle(backend));
    QVERIFY(!backend.isSearch());
    QCOMPARE(backend.currentUrl(), QUrl::fromLocalFile(path(QStringLiteral("Documents/Projects"))).toString());
}

void ExplorerBackendTest::placesExposeHome()
{
    ExplorerBackend backend;
    QVERIFY(waitIdle(backend));
    const QVariantList places = backend.places();
    QVERIFY(!places.isEmpty());
    bool hasGroup = false;
    bool hasHome = false;
    for (const QVariant &value : places) {
        const QVariantMap map = value.toMap();
        if (map.value(QStringLiteral("kind")).toString() == QLatin1String("group")) {
            hasGroup = true;
            QVERIFY(!map.value(QStringLiteral("text")).toString().isEmpty());
        } else if (map.value(QStringLiteral("kind")).toString() == QLatin1String("place")) {
            QVERIFY(!map.value(QStringLiteral("text")).toString().isEmpty());
            QVERIFY(!map.value(QStringLiteral("icon")).toString().isEmpty());
            if (map.value(QStringLiteral("url")).toString() == backend.homeUrl()) {
                hasHome = true;
            }
        }
    }
    QVERIFY(hasGroup);
    QVERIFY2(hasHome, "expected a Home place from KFilePlacesModel");
    QCOMPARE(backend.homeUrl(), QUrl::fromLocalFile(home()).toString());
}

void ExplorerBackendTest::rejectsInvalidInputAndRemoteOperations()
{
    ExplorerBackend backend;
    QVERIFY(waitIdle(backend));
    QSignalSpy opSpy(&backend, &ExplorerBackend::operationFinished);

    // Paste with an empty clipboard is rejected without a job.
    backend.paste();
    QVERIFY(!backend.errorMessage().isEmpty());
    backend.clearError();

    // Search only works in local folders. Move to an unsupported remote-looking
    // URL and verify the search request is refused honestly.
    backend.openUrl(QStringLiteral("mzansi-nosuchscheme://host/folder"));
    QVERIFY(waitIdle(backend));
    QVERIFY(!backend.isLocalFolder());
    backend.search(QStringLiteral("anything"));
    QVERIFY(backend.errorMessage().contains(QStringLiteral("local folders")));
    QVERIFY(!backend.isSearch());

    // Opening the terminal in a non-local location is refused.
    backend.clearError();
    backend.openInTerminal();
    QVERIFY(backend.errorMessage().contains(QStringLiteral("local folder")));
    backend.clearError();

    // Invalid typed input is rejected.
    backend.openUrl(QStringLiteral("   "));
    QVERIFY(!backend.errorMessage().isEmpty());
    backend.clearError();

    // Operations on an invalid/empty selection fail without spawning a job.
    backend.trashEntries({});
    QVERIFY(!backend.errorMessage().isEmpty());
    backend.clearError();
    backend.deleteEntries({});
    QVERIFY(!backend.errorMessage().isEmpty());
    backend.clearError();
    backend.renameEntry(QStringLiteral("not-a-url"), QStringLiteral("x"));
    QVERIFY(!backend.errorMessage().isEmpty());
    backend.clearError();
    // Every early rejection reports failure through operationFinished as well.
    QVERIFY(opSpy.count() >= 4);
    QCOMPARE(opSpy.last().at(0).toBool(), false);
}

QTEST_GUILESS_MAIN(ExplorerBackendTest)
#include "test_explorerbackend.moc"
