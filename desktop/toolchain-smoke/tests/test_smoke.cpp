#include "smoke_bridge.hpp"

#include <QQmlComponent>
#include <QQmlContext>
#include <QQmlEngine>
#include <QTest>
#include <QUrl>

#include <memory>

class ToolchainSmokeTest final : public QObject
{
    Q_OBJECT

private slots:
    void kf6ConfigRoundTrip();
    void qmlLoadsAndBindsBridge();
};

void ToolchainSmokeTest::kf6ConfigRoundTrip()
{
    const SmokeBridge bridge;
    QCOMPARE(bridge.coreVersion(), QStringLiteral("0.1.0"));
    QCOMPARE(bridge.engineName(), QStringLiteral("os.mzansi.Packages"));
    QCOMPARE(bridge.kf6RoundTrip(), QStringLiteral("0.1.0"));
}

void ToolchainSmokeTest::qmlLoadsAndBindsBridge()
{
    QQmlEngine engine;
    SmokeBridge bridge;
    engine.rootContext()->setContextProperty(QStringLiteral("bridge"), &bridge);

    QQmlComponent component(&engine, QUrl::fromLocalFile(QStringLiteral(MZANSI_SMOKE_QML)));
    QVERIFY2(component.status() == QQmlComponent::Ready, qPrintable(component.errorString()));

    std::unique_ptr<QObject> root(component.create(engine.rootContext()));
    QVERIFY(root != nullptr);
    QCOMPARE(root->objectName(), QStringLiteral("smokeRoot"));
    QCOMPARE(root->property("coreVersion").toString(), QStringLiteral("0.1.0"));
    QCOMPARE(root->property("engineName").toString(), QStringLiteral("os.mzansi.Packages"));
    QCOMPARE(root->property("kf6RoundTrip").toString(), QStringLiteral("0.1.0"));

    QObject *status = root->findChild<QObject *>(QStringLiteral("statusText"));
    QVERIFY(status != nullptr);
    QVERIFY(status->property("text").toString().contains(QStringLiteral("os.mzansi.Packages")));
}

QTEST_MAIN(ToolchainSmokeTest)
#include "test_smoke.moc"
