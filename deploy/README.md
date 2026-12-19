# Деплой Taza Aua на Oracle Cloud (Always Free)

Итог: сайт работает по `https://ваш-домен` с автоматическим сертификатом Let's Encrypt.
Схема: `интернет → Caddy (80/443, HTTPS) → frontend (Next.js) → backend (Rust) → SQLite`.
Наружу открыт только Caddy, backend и frontend доступны только внутри Docker-сети.

## 1. Виртуальная машина

1. Oracle Cloud → **Compute → Instances → Create instance**.
2. Image: **Ubuntu 24.04** (или 22.04).
3. Shape: **Ampere A1 (VM.Standard.A1.Flex)**, 2 OCPU и 12 ГБ RAM (в рамках Always Free).
   На маленькой AMD-машине (1 ГБ RAM) сборка Rust упадёт от нехватки памяти; если нужна именно она, сначала включите swap (шаг 3).
4. Скачайте SSH-ключ и создайте машину. Запишите её **публичный IP**.

## 2. Открыть порты 80 и 443

Порты закрыты в двух местах, и открыть их нужно **в обоих**.

**а) Security List (облачный файрвол).**
Instance → Subnet → Security List → **Add Ingress Rules**:

| Source CIDR | Protocol | Destination port |
|---|---|---|
| `0.0.0.0/0` | TCP | `80` |
| `0.0.0.0/0` | TCP | `443` |
| `0.0.0.0/0` | UDP | `443` (HTTP/3, по желанию) |

**б) iptables на самой машине** (в образах Oracle по умолчанию всё, кроме SSH, запрещено):

```bash
ssh -i key.pem ubuntu@<IP>
sudo iptables -I INPUT 6 -m state --state NEW -p tcp --dport 80 -j ACCEPT
sudo iptables -I INPUT 6 -m state --state NEW -p tcp --dport 443 -j ACCEPT
sudo iptables -I INPUT 6 -m state --state NEW -p udp --dport 443 -j ACCEPT
sudo netfilter-persistent save
```

## 3. Docker (и swap, если машина маленькая)

```bash
curl -fsSL https://get.docker.com | sudo sh
sudo usermod -aG docker $USER && newgrp docker
docker compose version   # должна быть v2.x

# Только для машин с RAM < 4 ГБ:
sudo fallocate -l 4G /swapfile && sudo chmod 600 /swapfile
sudo mkswap /swapfile && sudo swapon /swapfile
echo '/swapfile none swap sw 0 0' | sudo tee -a /etc/fstab
```

## 4. Домен

Нужно имя, которое указывает на IP машины. Варианты:

- **Свой домен**: в DNS добавьте A-запись `taza-aua.example.com → <IP>`.
- **Бесплатно, DuckDNS**: зарегистрируйтесь на duckdns.org, создайте `taza-aua.duckdns.org` и укажите IP.
- **Для быстрой проверки, sslip.io**: имя `<IP>.sslip.io` (например `141.147.10.20.sslip.io`) само указывает на IP.
  Работает без регистрации, но сертификаты на этот домен общие для всех и иногда упираются в лимиты Let's Encrypt.

Проверка: `ping taza-aua.example.com` должен показывать IP вашей машины.

## 5. Запуск

```bash
git clone https://github.com/mansur2286969sgma/TAZA-AUA.git taza-aua
cd taza-aua
cp .env.example .env
nano .env
```

В `.env` обязательно:

```env
DOMAIN=taza-aua.example.com
SITE_URL=https://taza-aua.example.com
AI_API_KEY=...        # ключ Gemini, если нужен ИИ
```

```bash
docker compose -f compose.prod.yml up -d --build
docker compose -f compose.prod.yml logs -f caddy     # дождитесь "certificate obtained successfully"
```

Первая сборка на ARM занимает 5–10 минут (Rust компилируется в release). Потом откройте `https://ваш-домен`.

## Обслуживание

```bash
# Обновить до последней версии из GitHub
git pull && docker compose -f compose.prod.yml up -d --build

# Логи
docker compose -f compose.prod.yml logs -f backend

# Состояние сборщика данных и ИИ
docker compose -f compose.prod.yml exec backend curl -s localhost:8081/api/status

# Бэкап базы (SQLite) в текущую папку
docker compose -f compose.prod.yml exec backend sqlite3 /app/data/taza-aua.sqlite ".backup '/app/data/backup.sqlite'"
docker compose -f compose.prod.yml cp backend:/app/data/backup.sqlite ./taza-aua-backup-$(date +%F).sqlite
```

## Если что-то не работает

| Симптом | Что проверить |
|---|---|
| Сайт не открывается по IP/домену | Порты: Security List **и** iptables (шаг 2) |
| Caddy пишет `challenge failed` | DNS-запись указывает не на ту машину, или закрыт порт 80 |
| Сборка backend падает с `killed` | Не хватает памяти, включите swap (шаг 3) |
| На сайте «Собираем данные…» дольше пары минут | `logs backend`: нет доступа к `air-quality-api.open-meteo.com` |
| Советы помечены «по правилам» | Не задан или неверный `AI_API_KEY` (см. `/api/status`) |
