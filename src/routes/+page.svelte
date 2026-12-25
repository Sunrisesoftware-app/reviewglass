<script lang="ts">
  // The app has no "main" page: Tauri opens each window's own page directly. This route
  // exists only so a bare dev-server visit says where to go.
</script>

<main class="rg-surface rg-empty">
  <h2>ReviewGlass</h2>
  <p>
    Each window is a page: <a href="/dock">dock</a>, <a href="/glass">glass</a>,
    <a href="/diffwin">diff window</a>, <a href="/halo">halo</a>, <a href="/finder">finder</a>.
    They need the app around them; scripts/ui-harness shows them without it.
  </p>
</main>
