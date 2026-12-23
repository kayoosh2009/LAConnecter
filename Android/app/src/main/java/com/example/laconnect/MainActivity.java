package com.example.laconnect;

import android.content.SharedPreferences;
import android.os.Build;
import android.os.Bundle;
import android.widget.Button;
import android.widget.TextView;

import androidx.activity.EdgeToEdge;
import androidx.activity.result.ActivityResultLauncher;
import androidx.appcompat.app.AppCompatActivity;
import androidx.core.graphics.Insets;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowInsetsCompat;

import com.journeyapps.barcodescanner.ScanContract;
import com.journeyapps.barcodescanner.ScanOptions;

import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

public class MainActivity extends AppCompatActivity {

    private static final String PREFS_NAME = "lac_prefs";
    private static final String KEY_PC_NAME = "pc_name";
    private static final String KEY_PC_IP = "pc_ip";
    private static final String KEY_PC_PORT = "pc_port";

    private TextView tvStatus;
    private TextView tvSavedPc;
    private final ExecutorService executor = Executors.newSingleThreadExecutor();

    private final ActivityResultLauncher<ScanOptions> qrLauncher =
            registerForActivityResult(new ScanContract(), result -> {
                if (result.getContents() != null) {
                    handleQrPayload(result.getContents());
                }
            });

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        EdgeToEdge.enable(this);
        setContentView(R.layout.activity_main);
        ViewCompat.setOnApplyWindowInsetsListener(findViewById(R.id.main), (v, insets) -> {
            Insets systemBars = insets.getInsets(WindowInsetsCompat.Type.systemBars());
            v.setPadding(systemBars.left, systemBars.top, systemBars.right, systemBars.bottom);
            return insets;
        });

        tvStatus = findViewById(R.id.tvStatus);
        tvSavedPc = findViewById(R.id.tvSavedPc);
        Button btnScanQr = findViewById(R.id.btnScanQr);

        loadSavedPc();

        btnScanQr.setOnClickListener(v -> {
            ScanOptions options = new ScanOptions();
            options.setPrompt("Scan QR code on PC");
            options.setBeepEnabled(false);
            options.setOrientationLocked(true);
            qrLauncher.launch(options);
        });
    }

    private void loadSavedPc() {
        SharedPreferences prefs = getSharedPreferences(PREFS_NAME, MODE_PRIVATE);
        String name = prefs.getString(KEY_PC_NAME, null);
        String ip = prefs.getString(KEY_PC_IP, null);
        int port = prefs.getInt(KEY_PC_PORT, 0);

        if (name != null && ip != null && port > 0) {
            tvSavedPc.setText("Saved: " + name + " (" + ip + ":" + port + ")");
        }
    }

    private void handleQrPayload(String jsonStr) {
        try {
            JSONObject obj = new JSONObject(jsonStr);
            String name = obj.getString("name");
            String ip = obj.getString("ip");
            int port = obj.getInt("port");

            tvStatus.setText("Connecting to " + name + "...");
            connectToPc(name, ip, port);
        } catch (Exception e) {
            tvStatus.setText("Invalid QR code");
        }
    }

    private void connectToPc(String pcName, String ip, int port) {
        executor.execute(() -> {
            try (Socket socket = new Socket()) {
                socket.connect(new InetSocketAddress(ip, port), 5000);

                String deviceName = Build.MANUFACTURER + " " + Build.MODEL;
                OutputStream out = socket.getOutputStream();
                out.write((deviceName + "\n").getBytes(StandardCharsets.UTF_8));
                out.flush();

                BufferedReader reader = new BufferedReader(
                        new InputStreamReader(socket.getInputStream(), StandardCharsets.UTF_8));
                String reply = reader.readLine();

                runOnUiThread(() -> {
                    if ("OK_PAIRED".equals(reply)) {
                        savePc(pcName, ip, port);
                        tvStatus.setText("Connected: " + pcName);
                    } else {
                        tvStatus.setText("Unexpected reply: " + reply);
                    }
                });
            } catch (Exception e) {
                runOnUiThread(() -> tvStatus.setText("Connection failed: " + e.getMessage()));
            }
        });
    }

    private void savePc(String name, String ip, int port) {
        getSharedPreferences(PREFS_NAME, MODE_PRIVATE)
                .edit()
                .putString(KEY_PC_NAME, name)
                .putString(KEY_PC_IP, ip)
                .putInt(KEY_PC_PORT, port)
                .apply();
        tvSavedPc.setText("Saved: " + name + " (" + ip + ":" + port + ")");
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        executor.shutdownNow();
    }
}