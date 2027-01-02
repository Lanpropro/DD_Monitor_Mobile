package io.github.lanpropro.ddmonitor.gpui;

import android.content.Context;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.AtomicFile;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.security.KeyStore;
import java.util.Arrays;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;
import org.json.JSONObject;

final class AccountStore implements AccountBook.Storage {
    private final String name;
    private static final String ALGORITHM="AES/GCM/NoPadding";
    private final AtomicFile file;
    AccountStore(Context context) {
        this(new File(context.getNoBackupFilesDir(),"bili-v1.bin"),"ddmonitor.bilibili.v1");
    }
    AccountStore(File target,String alias) {
        name=alias;
        file=new AtomicFile(target);
    }
    private SecretKey key(boolean create) throws Exception {
        KeyStore keys=KeyStore.getInstance("AndroidKeyStore");
        keys.load(null);
        SecretKey key=(SecretKey)keys.getKey(name,null);
        if (key!=null) return key;
        if (!create) throw new IOException("Missing key");
        KeyGenerator generator=KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES,"AndroidKeyStore");
        generator.init(new KeyGenParameterSpec.Builder(name,KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
            .setKeySize(256).setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build());
        return generator.generateKey();
    }
    AccountBook load() throws Exception {
        byte[] data;
        try {
            data=file.readFully();
        } catch (java.io.FileNotFoundException absent) {
            if (file.getBaseFile().exists() || new File(file.getBaseFile()+".bak").exists()) throw absent;
            return new AccountBook();
        }
        if (data.length<28) throw new IOException("Invalid account file");
        Cipher cipher=Cipher.getInstance(ALGORITHM);
        cipher.init(Cipher.DECRYPT_MODE,key(false),new GCMParameterSpec(128,data,0,12));
        byte[] clear=cipher.doFinal(data,12,data.length-12);
        try {
            return AccountBook.decode(new JSONObject(new String(clear,StandardCharsets.UTF_8)));
        } finally {
            Arrays.fill(clear,(byte)0);
        }
    }
    @Override public void save(AccountBook book) throws Exception {
        Cipher cipher=Cipher.getInstance(ALGORITHM);
        cipher.init(Cipher.ENCRYPT_MODE,key(true));
        byte[] iv=cipher.getIV();
        if (iv.length!=12) throw new IOException("Unexpected nonce length");
        byte[] clear=book.encode().toString().getBytes(StandardCharsets.UTF_8);
        byte[] encrypted;
        try { encrypted=cipher.doFinal(clear); }
        finally { Arrays.fill(clear,(byte)0); }
        FileOutputStream stream=file.startWrite();
        try {
            stream.write(iv);
            stream.write(encrypted);
            stream.getFD().sync();
            file.finishWrite(stream);
        } catch (IOException failure) {
            file.failWrite(stream);
            throw failure;
        }
        byte[] committed=file.readFully();
        if (committed.length!=iv.length+encrypted.length || !Arrays.equals(iv,Arrays.copyOf(committed,iv.length))
                || !Arrays.equals(encrypted,Arrays.copyOfRange(committed,iv.length,committed.length)))
            throw new IOException("Commit failed");
    }
}
