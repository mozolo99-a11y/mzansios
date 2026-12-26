#pragma once

#include <QJsonObject>
#include <QObject>
#include <QString>
#include <QVariantMap>

class HardwareBackend : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QVariantMap inventory READ inventory NOTIFY changed)
    Q_PROPERTY(QVariantMap profile READ profile NOTIFY changed)
    Q_PROPERTY(QVariantMap firmware READ firmware NOTIFY changed)
    Q_PROPERTY(QString errorMessage READ errorMessage NOTIFY changed)
    Q_PROPERTY(bool loading READ loading NOTIFY changed)
    Q_PROPERTY(bool available READ available NOTIFY changed)

public:
    explicit HardwareBackend(QObject *parent = nullptr);
    QVariantMap inventory() const { return m_inventory; }
    QVariantMap profile() const { return m_profile; }
    QVariantMap firmware() const { return m_firmware; }
    QString errorMessage() const { return m_errorMessage; }
    bool loading() const { return m_loading; }
    bool available() const { return m_available; }

    Q_INVOKABLE void refresh();

signals:
    void changed();

private:
    QJsonObject call(const QString &method, QString *error) const;
    QVariantMap m_inventory;
    QVariantMap m_profile;
    QVariantMap m_firmware;
    QString m_errorMessage;
    bool m_loading = false;
    bool m_available = false;
};
