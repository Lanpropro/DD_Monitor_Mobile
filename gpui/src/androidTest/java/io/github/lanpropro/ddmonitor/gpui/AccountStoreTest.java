package io.github.lanpropro.ddmonitor.gpui;

import android.content.Context;
import java.io.File;
import java.nio.file.Files;
import java.nio.charset.StandardCharsets;
import java.security.KeyStore;
import java.util.UUID;

final class AccountStoreTest {
    static void verify(Context context) {
        String alias="ddmonitor.test."+UUID.randomUUID();
        File target=new File(context.getCacheDir(),alias);
        AccountStore store=new AccountStore(target,alias);
        try {
            AccountBook.User user=new AccountBook.User(23,"offline test","fixture-A","fixture-B","");
            new AccountBook().change(store,user,0,23,0);
            byte[] encrypted=Files.readAllBytes(target.toPath());
            if (new String(encrypted,StandardCharsets.ISO_8859_1).contains("fixture-") ||
                    !store.load().active().name.equals(user.name)) throw new IllegalStateException();
            store.load().change(store,null,23,0,0);
            if (store.load().active()!=null || !store.load().users.isEmpty()) throw new IllegalStateException();
            Files.write(target.toPath(),new byte[]{1,2,3});
            try {
                store.load();
                throw new IllegalStateException();
            } catch (java.io.IOException expected) {
                if (target.length()!=3) throw new IllegalStateException();
            }
        } catch (Exception failed) {
            throw new IllegalStateException("Account storage regression",failed);
        } finally {
            target.delete();
            try {
                KeyStore keys=KeyStore.getInstance("AndroidKeyStore");
                keys.load(null);
                keys.deleteEntry(alias);
            } catch (Exception failed) { throw new IllegalStateException(failed); }
        }
    }
}
