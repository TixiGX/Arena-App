# Security Policy

## Segnalazione vulnerabilità
Non aprire issue pubbliche per vulnerabilità di sicurezza. Segnala privatamente ai maintainer tramite GitHub Security Advisories del repository.

## Garanzie di sicurezza del client
- Nessuna telemetria o tracciamento.
- Chiavi API archiviate nel portachiavi nativo del sistema operativo (`keyring`), mai in chiaro su disco o nei log.
- Connessioni esclusivamente HTTPS/TLS (`rustls-tls`).
