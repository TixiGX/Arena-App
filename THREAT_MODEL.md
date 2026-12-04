# Modello delle Minacce e Checklist di Sicurezza

## Modello delle Minacce (Sintetico)
1. **Esposizione della chiave API**:
   - *Rischio*: lettura da file di configurazione o log.
   - *Mitigazione*: uso esclusivo di `keyring` nativo (Keychain/Credential Manager/Secret Service); nessun logging di header `Authorization` o input utente.
2. **Intercettazione traffico (MitM)**:
   - *Rischio*: downgrade HTTP o certificati non validi.
   - *Mitigazione*: `https_only(true)` in produzione con `rustls-tls` e validazione certificati standard.
3. **Abuso di prompt/input**:
   - *Rischio*: prompt vuoti o payload eccessivi.
   - *Mitigazione*: validazione in `arena-domain` (`MAX_PROMPT_CHARS = 32_000`).
4. **Violazione privacy utente**:
   - *Rischio*: invio dati senza consapevolezza.
   - *Mitigazione*: consenso esplicito pre-invio (`data_sharing_notice_accepted`), dati locali cancellabili con un clic (`wipe_all`).

## Checklist di Sicurezza
- [x] Nessun segreto o chiave API nel repository.
- [x] Nessuna telemetria attiva di default.
- [x] Nessuno scraping o reverse engineering di endpoint privati.
- [x] Errori HTTP/rete sanitizzati prima della visualizzazione in UI.
