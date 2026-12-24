package dev.alwaysandforever.love;

import android.content.SharedPreferences;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.UUID;

/**
 * Every Ely.by account signed in on this phone, kept in the app's SharedPreferences ("love":
 * `accounts`, a JSON list, and `active`, the uuid that plays). Each account has its own client
 * token, so signing one in or out never touches another's sign-in. Ely.by's Yggdrasil server
 * (authserver.ely.by/auth/) does the work: authenticate (with "password:code" for two-factor),
 * refresh and invalidate, as the PC launcher does.
 */
final class Accounts {
    static final String AUTH = "https://authserver.ely.by/auth/";

    static final class Account {
        String name = "";
        String uuid = "";
        String accessToken = "";
        String clientToken = "";
        /** What was typed to sign in (username or email), to fill the form when it runs out. */
        String login = "";
        /** Ely.by refused the token: it needs its password again. */
        boolean needsSignIn;

        JSONObject json() throws Exception {
            return new JSONObject()
                    .put("name", name).put("uuid", uuid)
                    .put("accessToken", accessToken).put("clientToken", clientToken)
                    .put("login", login).put("needsSignIn", needsSignIn);
        }

        static Account of(JSONObject o) {
            Account a = new Account();
            a.name = o.optString("name", "");
            a.uuid = o.optString("uuid", "");
            a.accessToken = o.optString("accessToken", "");
            a.clientToken = o.optString("clientToken", "");
            a.login = o.optString("login", "");
            a.needsSignIn = o.optBoolean("needsSignIn", false);
            return a;
        }
    }

    /** What a sign-in came to. */
    static final class Result {
        Account account;
        String error;
        boolean needsCode;
    }

    private final SharedPreferences prefs;

    Accounts(SharedPreferences prefs) {
        this.prefs = prefs;
        migrate();
    }

    /** The single account the first Android launcher kept, moved into the list once. */
    private void migrate() {
        String token = prefs.getString("accessToken", null);
        String name = prefs.getString("name", null);
        String uuid = prefs.getString("uuid", null);
        if (token == null || name == null || uuid == null) return;
        synchronized (this) {
            List<Account> all = list();
            boolean known = false;
            for (Account a : all) if (a.uuid.equals(uuid)) known = true;
            if (!known) {
                Account a = new Account();
                a.name = name;
                a.uuid = uuid;
                a.accessToken = token;
                a.clientToken = prefs.getString("clientToken", UUID.randomUUID().toString());
                all.add(a);
                save(all);
                if (active() == null) setActive(uuid);
            }
            prefs.edit().remove("accessToken").remove("name").remove("uuid").apply();
        }
    }

    synchronized List<Account> list() {
        List<Account> out = new ArrayList<>();
        try {
            JSONArray array = new JSONArray(prefs.getString("accounts", "[]"));
            for (int i = 0; i < array.length(); i++) out.add(Account.of(array.getJSONObject(i)));
        } catch (Exception ignored) {
        }
        return out;
    }

    private synchronized void save(List<Account> all) {
        JSONArray array = new JSONArray();
        try {
            for (Account a : all) array.put(a.json());
        } catch (Exception ignored) {
        }
        prefs.edit().putString("accounts", array.toString()).apply();
    }

    /** The account that plays: the chosen one, else the first. */
    synchronized Account active() {
        List<Account> all = list();
        String id = prefs.getString("active", null);
        for (Account a : all) if (a.uuid.equals(id)) return a;
        return all.isEmpty() ? null : all.get(0);
    }

    synchronized void setActive(String uuid) {
        prefs.edit().putString("active", uuid).apply();
    }

    private synchronized void put(Account account) {
        List<Account> all = list();
        boolean replaced = false;
        for (int i = 0; i < all.size(); i++) {
            if (all.get(i).uuid.equals(account.uuid)) {
                all.set(i, account);
                replaced = true;
            }
        }
        if (!replaced) all.add(account);
        save(all);
    }

    /** Signs in (blocking). `code` is the two-factor code, or empty. */
    Result signIn(String login, String password, String code) {
        Result r = new Result();
        try {
            String clientToken = UUID.randomUUID().toString();
            JSONObject body = new JSONObject();
            body.put("username", login);
            body.put("password", code == null || code.isEmpty() ? password : password + ":" + code);
            body.put("clientToken", clientToken);
            body.put("requestUser", true);
            Net.Reply reply = Net.postJson(AUTH + "authenticate", body);
            if (reply.code == 200) {
                JSONObject json = new JSONObject(reply.body);
                JSONObject profile = json.optJSONObject("selectedProfile");
                if (profile == null) {
                    r.error = "That Ely.by account has no Minecraft profile.";
                    return r;
                }
                Account a = new Account();
                a.name = profile.getString("name");
                a.uuid = profile.getString("id");
                a.accessToken = json.getString("accessToken");
                a.clientToken = json.optString("clientToken", clientToken);
                a.login = login;
                put(a);
                setActive(a.uuid);
                r.account = a;
                return r;
            }
            String message = errorMessage(reply);
            r.needsCode = message.toLowerCase().contains("two factor");
            r.error = r.needsCode ? "Enter the code from your authenticator app, then sign in again." : message;
        } catch (Exception e) {
            r.error = "Couldn't reach Ely.by: " + e.getMessage();
        }
        return r;
    }

    /**
     * Renews an account's token (blocking). Returns null when it may play, or why not. Offline or
     * with Ely.by down it keeps the token it has, which still plays single player.
     */
    String refresh(Account a) {
        try {
            JSONObject body = new JSONObject();
            body.put("accessToken", a.accessToken);
            body.put("clientToken", a.clientToken);
            body.put("requestUser", true);
            Net.Reply reply = Net.postJson(AUTH + "refresh", body);
            if (reply.code == 200) {
                JSONObject json = new JSONObject(reply.body);
                a.accessToken = json.getString("accessToken");
                a.clientToken = json.optString("clientToken", a.clientToken);
                JSONObject profile = json.optJSONObject("selectedProfile");
                if (profile != null) {
                    a.name = profile.optString("name", a.name);
                    a.uuid = profile.optString("id", a.uuid);
                }
                a.needsSignIn = false;
                put(a);
                return null;
            }
            if (reply.code == 401 || reply.code == 403) {
                a.needsSignIn = true;
                put(a);
                return a.name + "'s Ely.by sign-in ran out. Sign in again.";
            }
            return null;
        } catch (Exception e) {
            return null;
        }
    }

    /** Takes the account off this phone and tells Ely.by to forget its token. */
    void remove(final Account a) {
        synchronized (this) {
            List<Account> all = list();
            List<Account> kept = new ArrayList<>();
            for (Account o : all) if (!o.uuid.equals(a.uuid)) kept.add(o);
            save(kept);
            if (a.uuid.equals(prefs.getString("active", null))) {
                if (kept.isEmpty()) prefs.edit().remove("active").apply();
                else setActive(kept.get(0).uuid);
            }
        }
        new Thread(() -> {
            try {
                JSONObject body = new JSONObject();
                body.put("accessToken", a.accessToken);
                body.put("clientToken", a.clientToken);
                Net.postJson(AUTH + "invalidate", body);
            } catch (Exception ignored) {
            }
        }).start();
    }

    static String errorMessage(Net.Reply reply) {
        try {
            String message = new JSONObject(reply.body).optString("errorMessage", "");
            if (!message.isEmpty()) return message;
        } catch (Exception ignored) {
        }
        return "Ely.by said no (" + reply.code + ").";
    }
}
