package id.survey.rover;

/** Server address and its public (anon) API key. The key is public by design: every data
 *  access is checked against the rover's own token inside the server functions. */
public final class Defaults {
    private Defaults() {}
    public static final String SERVER_URL = "https://dsfjtmyajhmeuexiykzm.supabase.co";
    public static final String ANON_KEY = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6ImRzZmp0bXlhamhtZXVleGl5a3ptIiwicm9sZSI6ImFub24iLCJpYXQiOjE3OTU4MzI4NzQsImV4cCI6MjExMTQwODg3NH0.cRmi3J77v3XVetpUEaTMM843bmiTl_NUuNG-OB9k8Go";
}
