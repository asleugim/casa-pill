# Security

Please **do not open a public issue** for a security problem. Use **Report a vulnerability** in the [Security tab](../../security) of this repository, in English or Portuguese. Only the maintainers can read it.

Say what someone could do, how to reproduce it and which version you used. Never send a real token, your home's address or your `token.bin`: an example is enough.

Only the latest version gets fixes.

## What Casa Pill protects

- The password is typed on the Home Assistant page, in the browser.
- The access is encrypted with Windows DPAPI for the current user. Another program running as the same user can still read it, as with most desktop apps.
- The access is only sent to the home it was issued for. An invalid HTTPS certificate is refused, with no option to ignore it.
- The sign-in listens on `127.0.0.1` only, for at most 5 minutes, and refuses an answer whose `state` does not match.

---

# Segurança

**Não abra um aviso público** para uma falha de segurança. Use **Report a vulnerability** na [aba Security](../../security) deste repositório, em português ou inglês. Só quem mantém o projeto lê. Nunca mande um token de verdade, o endereço da sua casa ou o seu `token.bin`.
