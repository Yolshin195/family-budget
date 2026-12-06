#!/usr/bin/env bash
# Цепочка TLS-сертификата сайта: для каждого звена — кому выдан, издатель, тип ключа и срок действия.
# Запуск: scripts/check-cert.sh [домен] (по умолчанию family-budget-555.ru). Нужен только openssl;
# работает и с OpenSSL (Linux), и с LibreSSL (macOS).
set -euo pipefail

host=${1:-family-budget-555.ru}
port=${2:-443}
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT

# Сервер отдаёт лист и промежуточные сертификаты; корень берётся из хранилища системы. Код выхода s_client
# не смотрим (он бывает ненулевым и при полученной цепочке) — проверяем, что сертификаты пришли.
{ openssl s_client -connect "$host:$port" -servername "$host" -showcerts </dev/null 2>/dev/null || true; } \
  | awk -v d="$dir" '/BEGIN CERTIFICATE/ { n++; p = 1 } p { print > (d "/" n ".pem") } /END CERTIFICATE/ { p = 0 }'

n=$(find "$dir" -name '*.pem' | wc -l | tr -d ' ')
[ "$n" -gt 0 ] || { echo "Не удалось получить сертификат $host:$port" >&2; exit 1; }

echo "$host:$port — звеньев в цепочке: $n (0 — сертификат сайта)"
for i in $(seq 1 "$n"); do
  f="$dir/$i.pem"
  text=$(openssl x509 -in "$f" -noout -text)
  algo=$(printf '%s\n' "$text" | sed -n 's/^ *Public Key Algorithm: *//p' | head -1)
  bits=$(printf '%s\n' "$text" | sed -n 's/^ *\(RSA \)\{0,1\}Public-Key: *(\([0-9]*\) bit).*/\2/p' | head -1)
  curve=$(printf '%s\n' "$text" | sed -n -e 's/^ *ASN1 OID: *//p' -e 's/^ *NIST CURVE: *//p' | head -1)
  case $algo in
    id-ecPublicKey) key="ECDSA ${curve:-?} (${bits:-?} бит)" ;;
    rsaEncryption) key="RSA ${bits:-?} бит" ;;
    *) key="$algo" ;;
  esac
  echo
  echo "[$((i - 1))] кому выдан: $(openssl x509 -in "$f" -noout -subject | sed 's/^subject= *//')"
  echo "    издатель:  $(openssl x509 -in "$f" -noout -issuer | sed 's/^issuer= *//')"
  echo "    ключ:      $key"
  echo "    подпись:   $(printf '%s\n' "$text" | sed -n 's/^ *Signature Algorithm: *//p' | head -1)"
  echo "    действует: до $(openssl x509 -in "$f" -noout -enddate | sed 's/^notAfter=//')"
done
