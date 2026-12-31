package dev.rusting;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.security.SecureRandom;
import java.util.ArrayDeque;
import java.util.List;
import javax.net.ssl.SSLSocket;
import javax.net.ssl.SSLSocketFactory;

/**
 * Reads a Twitch channel's chat, without signing in and without being able to
 * write to it. Everything that arrives is a stranger's text.
 */
public final class Twitch {
    private static final int KEPT = 8, LONGEST = 90;

    private final ArrayDeque<String> lines = new ArrayDeque<>();
    private String channel = "";
    private volatile Socket socket;
    private Thread thread;

    /** Starts, changes or, with an empty name, stops. */
    synchronized void follow(String wanted) {
        if (wanted.equals(channel)) {
            return;
        }
        channel = wanted;
        lines.clear();
        if (thread != null) {
            thread.interrupt();
            thread = null;
        }
        close(socket);
        if (!wanted.isEmpty()) {
            thread = new Thread(() -> listen(wanted), "rusting-twitch");
            thread.setDaemon(true);
            thread.start();
        }
    }

    synchronized List<String> lines() {
        return List.copyOf(lines);
    }

    private synchronized void add(String from, String line) {
        if (from.equals(channel)) {
            lines.add(line);
            while (lines.size() > KEPT) {
                lines.remove();
            }
        }
    }

    private void listen(String name) {
        while (!Thread.currentThread().isInterrupted()) {
            try (SSLSocket open = (SSLSocket) SSLSocketFactory.getDefault().createSocket()) {
                socket = open;
                var parameters = open.getSSLParameters();
                // the certificate has to be Twitch's own
                parameters.setEndpointIdentificationAlgorithm("HTTPS");
                open.setSSLParameters(parameters);
                open.connect(new InetSocketAddress("irc.chat.twitch.tv", 6697), 10_000);
                open.setSoTimeout(6 * 60_000);
                OutputStream out = open.getOutputStream();
                // "justinfan" and a number is Twitch's read-only guest
                send(out, "CAP REQ :twitch.tv/tags");
                send(out, "NICK justinfan" + (10_000 + new SecureRandom().nextInt(80_000)));
                send(out, "JOIN #" + name);
                var in = new BufferedReader(new InputStreamReader(open.getInputStream(), StandardCharsets.UTF_8));
                for (String line = read(in); line != null; line = read(in)) {
                    if (line.startsWith("PING")) {
                        send(out, "PONG" + line.substring(4));
                        continue;
                    }
                    String said = said(line);
                    if (said != null) {
                        add(name, said);
                    }
                }
            } catch (IOException gone) {
                // try again shortly
            }
            try {
                Thread.sleep(10_000);
            } catch (InterruptedException stop) {
                return;
            }
        }
    }

    private static void send(OutputStream out, String line) throws IOException {
        out.write((line + "\r\n").getBytes(StandardCharsets.UTF_8));
        out.flush();
    }

    /** One line, refusing one that never ends. */
    private static String read(BufferedReader in) throws IOException {
        var line = new StringBuilder();
        for (int c = in.read(); c >= 0; c = in.read()) {
            if (c == '\n') {
                return line.toString().stripTrailing();
            }
            if (line.length() > 8192) {
                throw new IOException("line too long");
            }
            line.append((char) c);
        }
        return null;
    }

    /** "name: message" for a chat line, or null for anything else. */
    public static String said(String line) {
        String tags = "";
        if (line.startsWith("@")) {
            int space = line.indexOf(' ');
            if (space < 0) {
                return null;
            }
            tags = line.substring(1, space);
            line = line.substring(space + 1);
        }
        int command = line.indexOf(" PRIVMSG #");
        int text = command < 0 ? -1 : line.indexOf(" :", command);
        int bang = line.indexOf('!');
        if (text < 0 || !line.startsWith(":") || bang < 0 || bang > command) {
            return null;
        }
        String who = line.substring(1, bang);
        for (String tag : tags.split(";")) {
            if (tag.startsWith("display-name=") && tag.length() > 13) {
                who = tag.substring(13);
            }
        }
        String message = line.substring(text + 2);
        // commands for bots are only noise on screen
        if (message.startsWith("!")) {
            return null;
        }
        String shown = clean(who) + ": " + clean(message).replaceAll("(?i)\\b(?:https?://|www\\.)\\S+", "(link)");
        return shown.length() > LONGEST ? shown.substring(0, LONGEST) : shown;
    }

    /** Nothing that could restyle or reorder the text around it. */
    private static String clean(String text) {
        return text.replaceAll("[\\p{Cc}\\p{Cf}\u00a7]", "");
    }

    private static void close(Socket open) {
        if (open != null) {
            try {
                open.close();
            } catch (IOException done) {
                // already closed
            }
        }
    }
}
