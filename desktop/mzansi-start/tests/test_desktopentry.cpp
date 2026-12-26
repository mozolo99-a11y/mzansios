#include "desktopentry.hpp"

#include <QFile>
#include <QTemporaryDir>
#include <QTest>

class DesktopEntryTest final : public QObject
{
    Q_OBJECT

private slots:
    void parsesApplicationFields();
    void removesFieldCodesAndKeepsQuotedArguments();
    void rejectsNonApplicationsAndNoDisplayEntries();
    void appliesKdeVisibilityRules();
    void handlesEscapedAndLocalizedValues();
    void supportsEnvironmentPrefixAsPlainArguments();

private:
    static QString writeEntry(const QTemporaryDir &dir, const QString &name, const QByteArray &contents);
};

QString DesktopEntryTest::writeEntry(const QTemporaryDir &dir, const QString &name, const QByteArray &contents)
{
    const QString path = dir.filePath(name);
    QFile file(path);
    if (!file.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        return {};
    }
    file.write(contents);
    file.close();
    return path;
}

void DesktopEntryTest::parsesApplicationFields()
{
    QTemporaryDir dir;
    QVERIFY(dir.isValid());
    const QString path = writeEntry(dir, QStringLiteral("sample.desktop"), QByteArrayLiteral(
        "[Desktop Entry]\n"
        "Type=Application\n"
        "Name=Sample App\n"
        "GenericName=Sample Tool\n"
        "Comment=A test application\n"
        "Icon=sample-icon\n"
        "Exec=/bin/true --flag %U\n"
        "Terminal=false\n"
        "Categories=Utility;Development;\n"
        "Keywords=test;sample;\n"));
    QVERIFY(!path.isEmpty());

    const DesktopEntry entry = DesktopEntry::fromFile(path, QStringLiteral("sample.desktop"));
    QVERIFY(entry.valid);
    QCOMPARE(entry.id, QStringLiteral("sample.desktop"));
    QCOMPARE(entry.name, QStringLiteral("Sample App"));
    QCOMPARE(entry.genericName, QStringLiteral("Sample Tool"));
    QCOMPARE(entry.comment, QStringLiteral("A test application"));
    QCOMPARE(entry.icon, QStringLiteral("sample-icon"));
    QCOMPARE(entry.categories, QStringLiteral("Utility;Development;"));
    QCOMPARE(entry.command(), QStringList({QStringLiteral("/bin/true"), QStringLiteral("--flag")}));
    QVERIFY(entry.isLaunchable());
}

void DesktopEntryTest::removesFieldCodesAndKeepsQuotedArguments()
{
    const QStringList args = DesktopEntry::splitExec(QStringLiteral("myapp \"two words\" --file=%f %U 'single quoted' 100%%"));
    QCOMPARE(args, QStringList({QStringLiteral("myapp"), QStringLiteral("two words"), QStringLiteral("--file=%f"), QStringLiteral("%U"), QStringLiteral("single quoted"), QStringLiteral("100%%")}));

    QTemporaryDir dir;
    QVERIFY(dir.isValid());
    const QString path = writeEntry(dir, QStringLiteral("fields.desktop"), QByteArrayLiteral(
        "[Desktop Entry]\n"
        "Type=Application\n"
        "Name=Fields App\n"
        "Exec=myapp \"two words\" --file=%f %U %c %k 100%%\n"
        "Icon=fields\n"));
    const DesktopEntry entry = DesktopEntry::fromFile(path, QStringLiteral("fields.desktop"));
    const QStringList command = entry.command();
    QCOMPARE(command.size(), 6);
    QCOMPARE(command.at(0), QStringLiteral("myapp"));
    QCOMPARE(command.at(1), QStringLiteral("two words"));
    QCOMPARE(command.at(2), QStringLiteral("--file="));
    QCOMPARE(command.at(3), QStringLiteral("Fields App"));
    QCOMPARE(command.at(4), path);
    QCOMPARE(command.at(5), QStringLiteral("100%"));
}

void DesktopEntryTest::rejectsNonApplicationsAndNoDisplayEntries()
{
    QTemporaryDir dir;
    QVERIFY(dir.isValid());
    const QString linkPath = writeEntry(dir, QStringLiteral("link.desktop"), QByteArrayLiteral(
        "[Desktop Entry]\nType=Link\nName=Website\nURL=https://example.invalid/\n"));
    QVERIFY(!DesktopEntry::fromFile(linkPath, QStringLiteral("link.desktop")).valid);

    const QString noDisplayPath = writeEntry(dir, QStringLiteral("hidden.desktop"), QByteArrayLiteral(
        "[Desktop Entry]\nType=Application\nName=Hidden App\nExec=/bin/true\nNoDisplay=true\n"));
    const DesktopEntry noDisplay = DesktopEntry::fromFile(noDisplayPath, QStringLiteral("hidden.desktop"));
    QVERIFY(noDisplay.valid);
    QVERIFY(!noDisplay.isLaunchable());

    const QString hiddenPath = writeEntry(dir, QStringLiteral("deleted.desktop"), QByteArrayLiteral(
        "[Desktop Entry]\nType=Application\nName=Deleted App\nExec=/bin/true\nHidden=true\n"));
    QVERIFY(!DesktopEntry::fromFile(hiddenPath, QStringLiteral("deleted.desktop")).isLaunchable());

    const QString noExecPath = writeEntry(dir, QStringLiteral("noexec.desktop"), QByteArrayLiteral(
        "[Desktop Entry]\nType=Application\nName=No Exec\nIcon=noexec\n"));
    QVERIFY(!DesktopEntry::fromFile(noExecPath, QStringLiteral("noexec.desktop")).valid);
}

void DesktopEntryTest::appliesKdeVisibilityRules()
{
    QTemporaryDir dir;
    QVERIFY(dir.isValid());

    const QString gnomeOnly = writeEntry(dir, QStringLiteral("gnome.desktop"), QByteArrayLiteral(
        "[Desktop Entry]\nType=Application\nName=GNOME Only\nExec=/bin/true\nOnlyShowIn=GNOME;\n"));
    QVERIFY(!DesktopEntry::fromFile(gnomeOnly, QStringLiteral("gnome.desktop")).isLaunchable());

    const QString kdeAndGnome = writeEntry(dir, QStringLiteral("both.desktop"), QByteArrayLiteral(
        "[Desktop Entry]\nType=Application\nName=Both\nExec=/bin/true\nOnlyShowIn=KDE;GNOME;\n"));
    QVERIFY(DesktopEntry::fromFile(kdeAndGnome, QStringLiteral("both.desktop")).isLaunchable());

    const QString notKde = writeEntry(dir, QStringLiteral("notkde.desktop"), QByteArrayLiteral(
        "[Desktop Entry]\nType=Application\nName=Not KDE\nExec=/bin/true\nNotShowIn=KDE;\n"));
    QVERIFY(!DesktopEntry::fromFile(notKde, QStringLiteral("notkde.desktop")).isLaunchable());

    const QString missingTryExec = writeEntry(dir, QStringLiteral("missing.desktop"), QByteArrayLiteral(
        "[Desktop Entry]\nType=Application\nName=Missing Binary\nExec=/bin/true\nTryExec=mzansi-definitely-not-installed\n"));
    QVERIFY(!DesktopEntry::fromFile(missingTryExec, QStringLiteral("missing.desktop")).isLaunchable());

    const QString presentTryExec = writeEntry(dir, QStringLiteral("present.desktop"), QByteArrayLiteral(
        "[Desktop Entry]\nType=Application\nName=Present Binary\nExec=/bin/true\nTryExec=sh\n"));
    QVERIFY(DesktopEntry::fromFile(presentTryExec, QStringLiteral("present.desktop")).isLaunchable());
}

void DesktopEntryTest::handlesEscapedAndLocalizedValues()
{
    QTemporaryDir dir;
    QVERIFY(dir.isValid());
    const QString path = writeEntry(dir, QStringLiteral("escaped.desktop"), QByteArrayLiteral(
        "[Desktop Entry]\n"
        "Type=Application\n"
        "Name=English Name\n"
        "Name[de]=Deutscher Name\n"
        "Comment=Line one\\nLine two\n"
        "Exec=/bin/true\n"
        "[Desktop Action Extra]\n"
        "Name=Action Name\n"
        "Exec=/bin/false\n"));
    const DesktopEntry entry = DesktopEntry::fromFile(path, QStringLiteral("escaped.desktop"));
    QCOMPARE(entry.name, QStringLiteral("English Name"));
    QCOMPARE(entry.comment, QStringLiteral("Line one\nLine two"));
    QCOMPARE(entry.command(), QStringList({QStringLiteral("/bin/true")}));
}

void DesktopEntryTest::supportsEnvironmentPrefixAsPlainArguments()
{
    QTemporaryDir dir;
    QVERIFY(dir.isValid());
    const QString path = writeEntry(dir, QStringLiteral("env.desktop"), QByteArrayLiteral(
        "[Desktop Entry]\nType=Application\nName=Env App\nExec=env MZANSI_TEST=1 /bin/true %F\n"));
    const DesktopEntry entry = DesktopEntry::fromFile(path, QStringLiteral("env.desktop"));
    QCOMPARE(entry.command(), QStringList({QStringLiteral("env"), QStringLiteral("MZANSI_TEST=1"), QStringLiteral("/bin/true")}));
}

QTEST_MAIN(DesktopEntryTest)
#include "test_desktopentry.moc"
