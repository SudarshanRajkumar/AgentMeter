<script lang="ts">
  import { desktop } from "./data";
  import Workspace from "./Workspace.svelte";
  import "./style.css";
  let demo = $state(!desktop);
</script>

{#key demo}
  <Workspace {demo} toggle={() => (demo = !demo)} />
{/key}
