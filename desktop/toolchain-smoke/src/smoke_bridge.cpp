#include "smoke_bridge.hpp"

#include <KConfig>
#include <KConfigGroup>
#include <QTemporaryDir>

SmokeBridge::SmokeBridge(QObject *parent)
    : QObject(parent)
{
}

QString SmokeBridge::coreVersion() const
{
    return QStringLiteral("0.1.0");
}

QString SmokeBridge::engineName() const
{
    return QStringLiteral("os.mzansi.Packages");
}

QString SmokeBridge::kf6RoundTrip() const
{
    QTemporaryDir directory;
    if (!directory.isValid()) {
        return {};
    }

    const QString path = directory.filePath(QStringLiteral("smoke.rc"));
    {
        KConfig config(path, KConfig::SimpleConfig);
        KConfigGroup group(&config, QStringLiteral("Smoke"));
        group.writeEntry(QStringLiteral("CoreVersion"), coreVersion());
        if (!config.sync()) {
            return {};
        }
    }

    KConfig readBack(path, KConfig::SimpleConfig);
    const KConfigGroup group(&readBack, QStringLiteral("Smoke"));
    return group.readEntry(QStringLiteral("CoreVersion"), QString());
}
