# Setting up Microsoft sign-in

The launcher signs in with the **device code flow**: it shows a short code, the player enters it at
microsoft.com/link, and the launcher then goes Microsoft account → Xbox Live → XSTS → Minecraft
services → Minecraft profile. You need your own Azure app ID, and Mojang has to approve it.

## 1. Register an Azure app

1. Sign in at <https://portal.azure.com> with any Microsoft account (a free account works).
2. Open **Microsoft Entra ID → App registrations → New registration**.
3. Fill in:
   - **Name**: `VexClient Launcher`
   - **Supported account types**: **Personal Microsoft accounts only**
     (the launcher uses the `/consumers` endpoint, which is personal accounts only).
   - **Redirect URI**: platform **Public client/native (mobile & desktop)**, value
     `https://login.microsoftonline.com/common/oauth2/nativeclient`
4. Click **Register**, then copy the **Application (client) ID** from the Overview page.
5. Open **Authentication** (or **Authentication → Settings**), turn **Allow public client flows** to
   **Yes**, and save. The device code flow fails without this.
6. Nothing to add under **API permissions** and no client secret: the launcher asks for the
   `XboxLive.signin offline_access` scopes at sign-in time. A desktop app must never hold a secret.

## 2. Ask Mojang for Minecraft API access

New app IDs can't get a Minecraft token until Mojang approves them. Until then, sign-in gets through
Microsoft and Xbox and then fails at the Minecraft step (the launcher says
"Minecraft services refused the login (HTTP 403)").

1. Fill in Mojang's form: <https://aka.ms/mce-reviewappid> (it asks for the app's client ID, a contact
   email and what the app does).
2. Wait for approval. It is reviewed by hand and can take from days to a few weeks.

## 3. Put the client ID in the launcher

Any one of these:

- **For you only**: launcher **Settings → Accounts → Microsoft (Azure) client ID**. This saves it in
  `%USERPROFILE%\.vexlauncher\config.json` as `"msa_client_id"`.
- **For every player** (do this before you publish a release): set it in `src/config.rs`:
  `pub const DEFAULT_MSA_CLIENT_ID: &str = "your-client-id";` then build a release.
  The client ID is not a secret; it is fine inside the exe.

Then **Add account → Sign in with Microsoft**. The launcher opens microsoft.com/link and shows the code.

## Offline accounts

**Add account → Offline account** takes any name. The launcher starts the game with
`-Dvexclient.offline=true`, and VexClient then never connects to the Vex servers: no presence, roles or
cosmetic downloads (cosmetics already cached on the PC still show). Offline accounts can play
singleplayer and offline-mode servers only.

## If sign-in fails

| Message | Cause |
|---|---|
| "Microsoft sign-in isn't set up yet" | No client ID in Settings or `config.rs`. |
| "unauthorized_client" / "AADSTS70002" | **Allow public client flows** is off (step 1.5). |
| "AADSTS9002346" or similar about account type | The app isn't set to personal Microsoft accounts. |
| "HTTP 403" at the Minecraft step | Mojang hasn't approved the app ID yet (step 2). |
| "doesn't own Minecraft: Java Edition" | That Microsoft account has no Java Edition licence. |
| "no Xbox profile" | Sign in once at minecraft.net or xbox.com to create one. |
