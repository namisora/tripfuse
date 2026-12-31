// What Java applications see. The same input and output as app.js.
import com.fasterxml.jackson.databind.*;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import javax.xml.parsers.*;
import org.apache.commons.fileupload.*;
import org.w3c.dom.*;

public class App {
    static final ObjectMapper JSON = new ObjectMapper();

    static List<String> pair(String a, String b) { return List.of(a == null ? "" : a, b == null ? "" : b); }

    static Map<String, Object> multipart(String kind, byte[] body) {
        List<List<String>> fields = new ArrayList<>(), files = new ArrayList<>();
        FileUpload upload = new FileUpload();
        upload.setHeaderEncoding("UTF-8");
        RequestContext request = new RequestContext() {
            public String getCharacterEncoding() { return "UTF-8"; }
            public String getContentType() { return kind; }
            public int getContentLength() { return body.length; }
            public InputStream getInputStream() { return new ByteArrayInputStream(body); }
        };
        try {
            FileItemIterator i = upload.getItemIterator(request);
            while (i.hasNext()) {
                FileItemStream item = i.next();
                String value = new String(item.openStream().readAllBytes(), StandardCharsets.UTF_8);
                if (item.isFormField()) { fields.add(pair(item.getFieldName(), value)); }
                else { files.add(pair(item.getFieldName(), item.getName())); }
            }
        } catch (Exception e) {
            return null; // Spring, Struts and Tomcat refuse such a request as a whole
        }
        return Map.of("fields", fields, "files", files);
    }

    static void leaves(JsonNode n, List<List<String>> out) {
        if (n.isObject()) {
            n.fields().forEachRemaining(e -> { out.add(pair("key", e.getKey())); leaves(e.getValue(), out); });
        } else if (n.isArray()) { n.forEach(x -> leaves(x, out)); }
        else { out.add(pair(n.isTextual() ? "text" : "other", n.asText())); }
    }

    static void tree(Element e, List<List<String>> out) {
        NamedNodeMap a = e.getAttributes();
        for (int i = 0; i < a.getLength(); i++) { out.add(pair("attr", a.item(i).getNodeValue())); }
        for (Node c = e.getFirstChild(); c != null; c = c.getNextSibling()) {
            if (c instanceof Element) { tree((Element) c, out); }
            else if (c instanceof Text) { out.add(pair("text", c.getNodeValue())); }
        }
    }

    public static void main(String[] args) throws Exception {
        DataInputStream in = new DataInputStream(new BufferedInputStream(System.in));
        PrintStream out = new PrintStream(new FileOutputStream(FileDescriptor.out), false, "UTF-8");
        JSON.enable(DeserializationFeature.FAIL_ON_TRAILING_TOKENS);
        JSON.getFactory().enable(com.fasterxml.jackson.core.JsonGenerator.Feature.ESCAPE_NON_ASCII);
        DocumentBuilder xml = DocumentBuilderFactory.newInstance().newDocumentBuilder();
        xml.setErrorHandler(null);
        PrintStream quiet = new PrintStream(OutputStream.nullOutputStream());
        System.setErr(quiet);
        while (true) {
            byte[] kind, body;
            try { kind = in.readNBytes(in.readInt()); body = in.readNBytes(in.readInt()); } catch (EOFException e) { break; }
            Map<String, Object> seen = new HashMap<>();
            List<List<String>> fields = new ArrayList<>();
            String name = args[0].equals("multipart") ? "commons-fileupload" : args[0].equals("json") ? "jackson" : "java-dom";
            try {
                if (args[0].equals("multipart")) { seen.put(name, multipart(new String(kind, StandardCharsets.ISO_8859_1), body)); }
                else {
                    if (args[0].equals("json")) { leaves(JSON.readTree(body), fields); }
                    else { tree(xml.parse(new ByteArrayInputStream(body)).getDocumentElement(), fields); }
                    seen.put(name, Map.of("fields", fields, "files", List.of()));
                }
            } catch (Exception e) { seen.put(name, null); }
            out.println(JSON.writeValueAsString(seen));
            out.flush();
        }
    }
}
