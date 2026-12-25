<script lang="ts">
  // Every window is a page of its own under this layout; what they share is the look.
  import "$lib/theme.css";
  let { children } = $props();
</script>

{@render children()}
