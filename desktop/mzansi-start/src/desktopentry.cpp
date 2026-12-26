#include "desktopentry.hpp"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QStandardPaths>
#include <QTextStream>

namespace
{
QString unescapeValue(const QString &value)
{
    QString result;
    result.reserve(value.size());
    for (int i = 0; i < value.size(); ++i) {
        const QChar c = value.at(i);
        if (c != QLatin1Char('\\') || i + 1 >= value.size()) {
            result.append(c);
            continue;
        }
        const QChar next = value.at(++i);
        switch (next.unicode()) {
        case 's':
            result.append(QLatin1Char(' '));
            break;
        case 'n':
            result.append(QLatin1Char('\n'));
            break;
        case 't':
            result.append(QLatin1Char('\t'));
            break;
        case 'r':
            result.append(QLatin1Char('\r'));
            break;
        case '\\':
            result.append(QLatin1Char('\\'));
            break;
        case ';':
            result.append(QLatin1Char(';'));
            break;
        default:
            result.append(next);
            break;
        }
    }
    return result;
}

QStringList splitList(const QString &value)
{
    QStringList items;
    for (const QString &raw : value.split(QLatin1Char(';'), Qt::SkipEmptyParts)) {
        const QString item = unescapeValue(raw).trimmed();
        if (!item.isEmpty()) {
            items.append(item);
        }
    }
    return items;
}

bool executableAvailable(const QString &program)
{
    if (program.isEmpty()) {
        return true;
    }
    if (program.contains(QLatin1Char('/'))) {
        const QFileInfo info(program);
        return info.isFile() && info.isExecutable();
    }
    return !QStandardPaths::findExecutable(program).isEmpty();
}
} // namespace

DesktopEntry DesktopEntry::fromFile(const QString &filePath, const QString &desktopId)
{
    DesktopEntry entry;
    entry.id = desktopId;
    entry.desktopFile = filePath;

    QFile file(filePath);
    if (!file.open(QIODevice::ReadOnly | QIODevice::Text)) {
        return entry;
    }

    QTextStream stream(&file);
    stream.setEncoding(QStringConverter::Utf8);
    bool inDesktopEntry = false;
    bool sawType = false;
    bool typeIsApplication = false;

    while (!stream.atEnd()) {
        const QString rawLine = stream.readLine();
        const QString line = rawLine.trimmed();
        if (line.isEmpty() || line.startsWith(QLatin1Char('#'))) {
            continue;
        }
        if (line.startsWith(QLatin1Char('[')) && line.endsWith(QLatin1Char(']'))) {
            inDesktopEntry = (line == QStringLiteral("[Desktop Entry]"));
            continue;
        }
        if (!inDesktopEntry) {
            continue;
        }

        const qsizetype equals = line.indexOf(QLatin1Char('='));
        if (equals <= 0) {
            continue;
        }
        const QString key = line.left(equals).trimmed();
        // Ignore localized keys such as Name[de]; Mzansi Start uses the default value.
        if (key.contains(QLatin1Char('['))) {
            continue;
        }
        const QString value = unescapeValue(line.mid(equals + 1).trimmed());

        if (key == QStringLiteral("Type")) {
            sawType = true;
            typeIsApplication = (value == QStringLiteral("Application"));
        } else if (key == QStringLiteral("Name")) {
            entry.name = value;
        } else if (key == QStringLiteral("GenericName")) {
            entry.genericName = value;
        } else if (key == QStringLiteral("Comment")) {
            entry.comment = value;
        } else if (key == QStringLiteral("Icon")) {
            entry.icon = value;
        } else if (key == QStringLiteral("Exec")) {
            entry.exec = value;
        } else if (key == QStringLiteral("Path")) {
            entry.path = value;
        } else if (key == QStringLiteral("Categories")) {
            entry.categories = value;
        } else if (key == QStringLiteral("Keywords")) {
            entry.keywords = value;
        } else if (key == QStringLiteral("OnlyShowIn")) {
            entry.onlyShowIn = splitList(value);
        } else if (key == QStringLiteral("NotShowIn")) {
            entry.notShowIn = splitList(value);
        } else if (key == QStringLiteral("TryExec")) {
            entry.tryExec = value;
        } else if (key == QStringLiteral("Terminal")) {
            entry.terminal = (value.compare(QStringLiteral("true"), Qt::CaseInsensitive) == 0);
        } else if (key == QStringLiteral("NoDisplay")) {
            entry.noDisplay = (value.compare(QStringLiteral("true"), Qt::CaseInsensitive) == 0);
        } else if (key == QStringLiteral("Hidden")) {
            entry.hidden = (value.compare(QStringLiteral("true"), Qt::CaseInsensitive) == 0);
        }
    }

    entry.valid = sawType && typeIsApplication && !entry.name.isEmpty() && !entry.exec.isEmpty();
    return entry;
}

bool DesktopEntry::isLaunchable() const
{
    if (!valid || noDisplay || hidden) {
        return false;
    }
    if (!onlyShowIn.isEmpty() && !onlyShowIn.contains(QStringLiteral("KDE"))) {
        return false;
    }
    if (notShowIn.contains(QStringLiteral("KDE"))) {
        return false;
    }
    if (!executableAvailable(tryExec)) {
        return false;
    }
    return !command().isEmpty();
}

QStringList DesktopEntry::splitExec(const QString &commandLine)
{
    QStringList arguments;
    QString current;
    bool inSingleQuote = false;
    bool inDoubleQuote = false;
    bool tokenStarted = false;

    const auto flush = [&]() {
        if (tokenStarted) {
            arguments.append(current);
            current.clear();
            tokenStarted = false;
        }
    };

    for (int i = 0; i < commandLine.size(); ++i) {
        const QChar c = commandLine.at(i);
        if (inSingleQuote) {
            if (c == QLatin1Char('\'')) {
                inSingleQuote = false;
            } else {
                current.append(c);
            }
            continue;
        }
        if (inDoubleQuote) {
            if (c == QLatin1Char('"')) {
                inDoubleQuote = false;
            } else if (c == QLatin1Char('\\') && i + 1 < commandLine.size()) {
                const QChar next = commandLine.at(i + 1);
                if (next == QLatin1Char('"') || next == QLatin1Char('`') || next == QLatin1Char('$') || next == QLatin1Char('\\')) {
                    current.append(next);
                    ++i;
                } else {
                    current.append(c);
                }
            } else {
                current.append(c);
            }
            continue;
        }

        if (c == QLatin1Char('"')) {
            inDoubleQuote = true;
            tokenStarted = true;
        } else if (c == QLatin1Char('\'')) {
            inSingleQuote = true;
            tokenStarted = true;
        } else if (c.isSpace()) {
            flush();
        } else if (c == QLatin1Char('\\') && i + 1 < commandLine.size()) {
            current.append(commandLine.at(++i));
            tokenStarted = true;
        } else {
            current.append(c);
            tokenStarted = true;
        }
    }
    flush();
    return arguments;
}

QString DesktopEntry::expandFieldCodes(const QString &argument) const
{
    QString result;
    result.reserve(argument.size());
    for (int i = 0; i < argument.size(); ++i) {
        const QChar c = argument.at(i);
        if (c != QLatin1Char('%') || i + 1 >= argument.size()) {
            result.append(c);
            continue;
        }
        const QChar code = argument.at(++i);
        switch (code.unicode()) {
        case '%':
            result.append(QLatin1Char('%'));
            break;
        case 'c':
            result.append(name);
            break;
        case 'k':
            result.append(desktopFile);
            break;
        case 'f':
        case 'F':
        case 'u':
        case 'U':
        case 'd':
        case 'D':
        case 'n':
        case 'N':
        case 'i':
        case 'v':
        case 'm':
            // No file/URL is supplied when launching from the application menu.
            break;
        default:
            result.append(QLatin1Char('%'));
            result.append(code);
            break;
        }
    }
    return result;
}

QStringList DesktopEntry::command() const
{
    const QStringList raw = splitExec(exec);
    QStringList resolved;
    resolved.reserve(raw.size());
    for (const QString &argument : raw) {
        const QString expanded = expandFieldCodes(argument);
        if (!expanded.isEmpty()) {
            resolved.append(expanded);
        }
    }
    if (resolved.isEmpty() || resolved.first().isEmpty()) {
        return {};
    }
    return resolved;
}
