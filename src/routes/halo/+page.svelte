<script lang="ts">
  // The cursor halo: a ring that rides on the mouse pointer while the glass is in Follow
  // mode. Its whole purpose is peripheral: with the eyes on the glass, the ring says
  // where on the screen the pointer actually is. The window is click-through and
  // excluded from capture (see lib.rs), so it never lands in the picture.
  //
  // It is still. It used to breathe, which asked for attention at the edge of the eye
  // all day and cost a repaint per frame (28.9.2026); the pointer's own movement is what
  // makes it seen. Nothing here animates or listens, shown or hidden.
</script>

<div class="stage" aria-hidden="true"><div class="halo"></div></div>

<style>
  /* The window is larger than the ring and possibly not square: Windows imposes a
     minimum width on any top-level window. The ring is a fixed circle at the centre,
     which is where the rider puts the cursor. */
  .stage {
    display: grid;
    place-items: center;
    width: 100vw;
    height: 100vh;
  }
  /* Orange between two dark lines and a light one: it stands out on white, on black and
     on anything between, where orange alone was 2.3:1 on white. */
  .halo {
    box-sizing: border-box;
    width: 64px;
    height: 64px;
    border-radius: 50%;
    border: 4px solid #ff8c00;
    box-shadow:
      0 0 0 1px rgba(0, 0, 0, 0.7),
      0 0 0 2px rgba(255, 255, 255, 0.6),
      inset 0 0 0 1px rgba(0, 0, 0, 0.7);
    pointer-events: none;
  }
</style>
