# Configuración de OAuth de GitHub

## Crear/configurar la GitHub App

La GitHub App oficial existente de DevFlow (utilizada por Formyx) tiene App ID `6225382` y Client ID público `Iv23lincGUt8C6F0BAJY`. OAuth usa el **Client ID**, no el App ID. En la configuración de la App, habilita **Device Flow**. No se necesita un client secret en la aplicación. Configura permisos de repositorio y de cuenta estrictamente según los datos de lectura que se utilizarán. Autorizar la cuenta no instala la App: para repositorios privados, instala la App en la cuenta u organización y selecciona los repositorios permitidos. La organización puede requerir aprobación. Projects v2 puede necesitar permisos adicionales de Projects.

Para importación y consulta exclusivamente, conserva permisos de lectura. Para colaboración optativa, habilita Contents: Read and write y acepta el cambio de permisos de la instalación. La aplicación solo escribe al destino privado explícitamente autorizado. Para gestionar invitaciones desde Formyx habilita también Administration: Read and write y acepta el cambio de permisos. El usuario que invita debe administrar el repositorio privado. Consulta [Colaboración privada](TEAM_SYNC.md).

## Incluir el Client ID al compilar

Rust compila por defecto el Client ID oficial mediante `option_env!` con fallback integrado. Por eso las compilaciones oficiales macOS y Windows habilitan **Continuar con GitHub** sin `.env` ni variables adicionales. Los desarrolladores externos pueden sobrescribirlo en el entorno del proceso de compilación con `DEVFLOW_GITHUB_CLIENT_ID`; cambiarlo después no modifica un binario ya compilado. El Client ID es público y no es un Client Secret.

Las compilaciones oficiales no requieren configuración adicional:

```bash
npm run dev
```

Para probar con una GitHub App propia, los desarrolladores externos pueden sobrescribir el Client ID:

```bash
DEVFLOW_GITHUB_CLIENT_ID="Iv1..." npm run dev
```

El valor debe ser el Client ID de una GitHub App con Device Flow habilitado. No uses el App ID ni incorpores un Client Secret o claves privadas.

Build macOS Intel:

```bash
bash scripts/build-macos.sh x86_64
```

Build macOS ARM64:

```bash
bash scripts/build-macos.sh aarch64
```

Build Windows x64:

```bash
npm run build -- --target x86_64-pc-windows-msvc --bundles nsis
```

En Windows nativo, usa el proceso de compilación habitual; también incorpora el Client ID predeterminado. Para sobrescribirlo, establece `DEVFLOW_GITHUB_CLIENT_ID` en el entorno de ese proceso. No guardes credenciales de usuario ni tokens en variables de build, archivos versionados o logs.

## Renovación y almacenamiento de sesión

El flujo Device Flow solicita el único scope admitido para GitHub Apps, `offline_access`, que produce un token de acceso expirable y un refresh token. DevFlow espera el intervalo indicado por GitHub antes del primer sondeo y entre los siguientes; ante `slow_down`, aplica el nuevo intervalo informado (como mínimo, el intervalo anterior más cinco segundos). La renovación envía `client_id`, `grant_type=refresh_token` y el refresh token; GitHub permite omitir `client_secret` cuando la autorización se originó mediante Device Flow. La respuesta rota ambos tokens; DevFlow exige y guarda el refresh token nuevo. Si el token falta, expira o GitHub rechaza la renovación, se debe volver a autorizar mediante Device Flow: no se incorpora ningún Client Secret ni clave privada.

Al marcar recordar sesión, los datos de acceso/renovación se guardan en macOS Keychain o Windows Credential Manager; sin esa opción se mantienen solo en memoria. No se almacenan en SQLite ni se envían al frontend. Si el almacenamiento falla, la sesión no queda recordada. Desconectar quita la credencial local, pero no revoca el consentimiento en GitHub.

Referencias oficiales: [generar un token de usuario para una GitHub App](https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-user-access-token-for-a-github-app) y [renovar tokens de usuario](https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/refreshing-user-access-tokens).

La implementación de integración y las opciones de build describen el estado del código; no implican que una App registrada, el flujo real o las APIs de Keychain/Credential Manager se hayan verificado. La conexión real y el comportamiento del almacén nativo no se han verificado en este entorno/plataformas destino.
