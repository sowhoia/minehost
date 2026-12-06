<script module lang="ts">
  export type IconName =
    | "grass"
    | "play"
    | "stop"
    | "spinner"
    | "lan"
    | "port"
    | "jar"
    | "direct"
    | "relay"
    | "mixed"
    | "players"
    | "kick"
    | "shield"
    | "lock"
    | "unlock"
    | "copy"
    | "check"
    | "paste"
    | "refresh"
    | "link"
    | "voice"
    | "terminal"
    | "warning"
    | "update"
    | "diag"
    | "trash"
    | "pin"
    | "pin-filled"
    | "bell"
    | "bell-off"
    | "compass"
    | "pickaxe"
    | "server"
    | "pause";
</script>

<script lang="ts">
  let {
    name,
    size = 16,
    class: className = "",
  }: {
    name: IconName;
    size?: number;
    class?: string;
  } = $props();
</script>

<svg
  class="px-icon {className}"
  viewBox="0 0 16 16"
  width={size}
  height={size}
  shape-rendering="crispEdges"
  fill="currentColor"
  aria-hidden="true"
>
  {#if name === "grass"}
    <!-- Minecraft grass block: dark border + multi-tone emerald top + textured dirt -->
    <rect x="1" y="1" width="14" height="14" fill="#18120c" />
    <!-- dirt base -->
    <rect x="2" y="6" width="12" height="8" fill="#7a5230" />
    <rect x="3" y="8" width="2" height="2" fill="#634022" />
    <rect x="9" y="9" width="2" height="2" fill="#634022" />
    <rect x="6" y="11" width="3" height="2" fill="#59381d" />
    <rect x="12" y="11" width="2" height="2" fill="#634022" />
    <rect x="4" y="11" width="1" height="1" fill="#9c734b" />
    <rect x="10" y="7" width="1" height="1" fill="#9c734b" />
    <rect x="7" y="9" width="1" height="1" fill="#8b8b8b" />
    <!-- grass top & overhang teeth -->
    <rect x="2" y="2" width="12" height="4" fill="#5fbf4f" />
    <rect x="2" y="2" width="12" height="1" fill="#7ce06b" />
    <rect x="4" y="3" width="2" height="1" fill="#7ce06b" />
    <rect x="10" y="3" width="2" height="1" fill="#7ce06b" />
    <rect x="2" y="6" width="2" height="2" fill="#4aa03c" />
    <rect x="5" y="6" width="3" height="1" fill="#4aa03c" />
    <rect x="9" y="6" width="2" height="2" fill="#3d8731" />
    <rect x="12" y="6" width="2" height="1" fill="#4aa03c" />
    <rect x="6" y="7" width="1" height="1" fill="#3d8731" />
  {:else if name === "play"}
    <rect x="4" y="2" width="2" height="12" />
    <rect x="6" y="3" width="2" height="10" />
    <rect x="8" y="4" width="2" height="8" />
    <rect x="10" y="5" width="2" height="6" />
    <rect x="12" y="7" width="1" height="2" />
  {:else if name === "stop"}
    <rect x="3" y="3" width="10" height="10" />
  {:else if name === "pause"}
    <rect x="3" y="3" width="4" height="10" />
    <rect x="9" y="3" width="4" height="10" />
  {:else if name === "spinner"}
    <rect x="7" y="1" width="2" height="3" />
    <rect x="11" y="3" width="2" height="2" opacity="0.85" />
    <rect x="12" y="7" width="3" height="2" opacity="0.7" />
    <rect x="11" y="11" width="2" height="2" opacity="0.55" />
    <rect x="7" y="12" width="2" height="3" opacity="0.4" />
    <rect x="3" y="11" width="2" height="2" opacity="0.3" />
    <rect x="1" y="7" width="3" height="2" opacity="0.2" />
    <rect x="3" y="3" width="2" height="2" opacity="0.12" />
  {:else if name === "lan"}
    <!-- Broadcast waves + node base -->
    <rect x="4" y="2" width="8" height="2" />
    <rect x="2" y="4" width="2" height="2" />
    <rect x="12" y="4" width="2" height="2" />
    <rect x="5" y="6" width="6" height="2" />
    <rect x="4" y="8" width="1" height="1" />
    <rect x="11" y="8" width="1" height="1" />
    <rect x="7" y="10" width="2" height="2" />
    <rect x="5" y="13" width="6" height="2" />
  {:else if name === "port"}
    <!-- Network socket / ethernet jack -->
    <rect x="2" y="2" width="12" height="2" />
    <rect x="2" y="4" width="2" height="10" />
    <rect x="12" y="4" width="2" height="10" />
    <rect x="2" y="12" width="12" height="2" />
    <rect x="5" y="4" width="1" height="3" />
    <rect x="7" y="4" width="2" height="3" />
    <rect x="10" y="4" width="1" height="3" />
    <rect x="6" y="9" width="4" height="3" />
  {:else if name === "jar"}
    <!-- Server JAR bottle -->
    <rect x="5" y="1" width="6" height="2" />
    <rect x="6" y="3" width="4" height="2" />
    <rect x="4" y="5" width="8" height="1" />
    <rect x="3" y="6" width="2" height="8" />
    <rect x="11" y="6" width="2" height="8" />
    <rect x="4" y="13" width="8" height="2" />
    <rect x="5" y="9" width="6" height="4" opacity="0.65" />
    <rect x="6" y="7" width="1" height="1" />
  {:else if name === "direct"}
    <!-- Lightning bolt -->
    <rect x="8" y="1" width="3" height="2" />
    <rect x="6" y="3" width="4" height="2" />
    <rect x="4" y="5" width="5" height="2" />
    <rect x="3" y="7" width="10" height="2" />
    <rect x="7" y="9" width="5" height="2" />
    <rect x="6" y="11" width="4" height="2" />
    <rect x="5" y="13" width="3" height="2" />
  {:else if name === "relay"}
    <!-- Pixel globe / relay -->
    <rect x="5" y="1" width="6" height="2" />
    <rect x="3" y="3" width="2" height="2" />
    <rect x="11" y="3" width="2" height="2" />
    <rect x="1" y="5" width="2" height="6" />
    <rect x="13" y="5" width="2" height="6" />
    <rect x="3" y="11" width="2" height="2" />
    <rect x="11" y="11" width="2" height="2" />
    <rect x="5" y="13" width="6" height="2" />
    <rect x="3" y="7" width="10" height="2" />
    <rect x="7" y="3" width="2" height="10" />
    <rect x="5" y="5" width="1" height="6" opacity="0.6" />
    <rect x="10" y="5" width="1" height="6" opacity="0.6" />
  {:else if name === "mixed"}
    <!-- Hybrid direct bolt + relay node -->
    <rect x="4" y="1" width="3" height="2" />
    <rect x="3" y="3" width="3" height="2" />
    <rect x="2" y="5" width="6" height="2" />
    <rect x="5" y="7" width="3" height="2" />
    <rect x="4" y="9" width="3" height="2" />
    <rect x="10" y="4" width="3" height="2" opacity="0.7" />
    <rect x="12" y="6" width="2" height="4" opacity="0.7" />
    <rect x="10" y="10" width="3" height="2" opacity="0.7" />
    <rect x="9" y="12" width="5" height="2" />
    <rect x="9" y="8" width="2" height="2" />
  {:else if name === "players"}
    <!-- Two pixel player heads & shoulders -->
    <rect x="3" y="3" width="5" height="5" />
    <rect x="1" y="9" width="9" height="2" />
    <rect x="1" y="11" width="9" height="3" />
    <rect x="10" y="4" width="4" height="4" opacity="0.75" />
    <rect x="11" y="9" width="4" height="5" opacity="0.75" />
  {:else if name === "kick"}
    <!-- Door frame + eject arrow -->
    <rect x="2" y="2" width="6" height="2" />
    <rect x="2" y="4" width="2" height="8" />
    <rect x="2" y="12" width="6" height="2" />
    <rect x="6" y="7" width="6" height="2" />
    <rect x="10" y="5" width="2" height="2" />
    <rect x="12" y="7" width="2" height="2" />
    <rect x="10" y="9" width="2" height="2" />
  {:else if name === "shield"}
    <rect x="3" y="1" width="10" height="2" />
    <rect x="2" y="3" width="12" height="5" />
    <rect x="3" y="8" width="10" height="2" />
    <rect x="4" y="10" width="8" height="2" />
    <rect x="6" y="12" width="4" height="2" />
    <rect x="7" y="14" width="2" height="1" />
  {:else if name === "lock"}
    <rect x="5" y="2" width="6" height="2" />
    <rect x="4" y="4" width="2" height="3" />
    <rect x="10" y="4" width="2" height="3" />
    <rect x="3" y="7" width="10" height="7" />
    <rect x="7" y="9" width="2" height="3" fill="#0c0e12" />
  {:else if name === "unlock"}
    <rect x="5" y="1" width="6" height="2" />
    <rect x="4" y="3" width="2" height="4" />
    <rect x="10" y="3" width="2" height="2" />
    <rect x="3" y="7" width="10" height="7" />
    <rect x="7" y="9" width="2" height="3" fill="#0c0e12" />
  {:else if name === "copy"}
    <rect x="2" y="2" width="8" height="2" />
    <rect x="2" y="4" width="2" height="7" />
    <rect x="6" y="6" width="8" height="2" />
    <rect x="6" y="8" width="2" height="6" />
    <rect x="12" y="8" width="2" height="6" />
    <rect x="6" y="12" width="8" height="2" />
  {:else if name === "check"}
    <rect x="2" y="8" width="2" height="2" />
    <rect x="4" y="10" width="2" height="2" />
    <rect x="6" y="11" width="2" height="2" />
    <rect x="8" y="9" width="2" height="2" />
    <rect x="10" y="7" width="2" height="2" />
    <rect x="12" y="5" width="2" height="2" />
    <rect x="13" y="3" width="2" height="2" />
  {:else if name === "paste"}
    <!-- Clipboard -->
    <rect x="5" y="1" width="6" height="3" />
    <rect x="3" y="3" width="2" height="2" />
    <rect x="11" y="3" width="2" height="2" />
    <rect x="2" y="4" width="2" height="10" />
    <rect x="12" y="4" width="2" height="10" />
    <rect x="2" y="13" width="12" height="2" />
    <rect x="5" y="7" width="6" height="2" />
    <rect x="5" y="10" width="4" height="2" />
  {:else if name === "refresh"}
    <!-- Top clockwise arc -->
    <rect x="5" y="2" width="6" height="2" />
    <rect x="3" y="4" width="2" height="2" />
    <rect x="11" y="3" width="2" height="3" />
    <rect x="9" y="5" width="4" height="2" />
    <!-- Bottom clockwise arc -->
    <rect x="5" y="12" width="6" height="2" />
    <rect x="11" y="10" width="2" height="2" />
    <rect x="3" y="10" width="2" height="3" />
    <rect x="3" y="9" width="4" height="2" />
  {:else if name === "link"}
    <!-- Interlocking chain links -->
    <rect x="2" y="5" width="6" height="2" />
    <rect x="1" y="7" width="2" height="2" />
    <rect x="2" y="9" width="6" height="2" />
    <rect x="8" y="5" width="6" height="2" />
    <rect x="13" y="7" width="2" height="2" />
    <rect x="8" y="9" width="6" height="2" />
    <rect x="5" y="7" width="6" height="2" />
  {:else if name === "voice"}
    <!-- Microphone -->
    <rect x="6" y="2" width="4" height="6" />
    <rect x="5" y="3" width="6" height="4" />
    <rect x="3" y="6" width="2" height="3" />
    <rect x="11" y="6" width="2" height="3" />
    <rect x="4" y="9" width="8" height="2" />
    <rect x="7" y="11" width="2" height="2" />
    <rect x="5" y="13" width="6" height="2" />
  {:else if name === "terminal"}
    <!-- Frame + >_ prompt -->
    <rect x="1" y="2" width="14" height="2" />
    <rect x="1" y="4" width="2" height="10" />
    <rect x="13" y="4" width="2" height="10" />
    <rect x="1" y="12" width="14" height="2" />
    <rect x="4" y="6" width="2" height="1" />
    <rect x="5" y="7" width="2" height="2" />
    <rect x="4" y="9" width="2" height="1" />
    <rect x="8" y="9" width="4" height="2" />
  {:else if name === "warning"}
    <!-- Pixel triangle with ! -->
    <rect x="7" y="1" width="2" height="2" />
    <rect x="6" y="3" width="4" height="2" />
    <rect x="5" y="5" width="6" height="2" />
    <rect x="4" y="7" width="8" height="2" />
    <rect x="3" y="9" width="10" height="2" />
    <rect x="2" y="11" width="12" height="2" />
    <rect x="1" y="13" width="14" height="2" />
    <rect x="7" y="5" width="2" height="5" fill="#0c0e12" />
    <rect x="7" y="11" width="2" height="2" fill="#0c0e12" />
  {:else if name === "update"}
    <!-- Download/update arrow + tray -->
    <rect x="7" y="2" width="2" height="7" />
    <rect x="5" y="6" width="2" height="2" />
    <rect x="9" y="6" width="2" height="2" />
    <rect x="6" y="8" width="4" height="2" />
    <rect x="2" y="10" width="2" height="4" />
    <rect x="12" y="10" width="2" height="4" />
    <rect x="2" y="12" width="12" height="2" />
  {:else if name === "diag"}
    <!-- ECG / pulse line -->
    <rect x="1" y="8" width="3" height="2" />
    <rect x="4" y="6" width="2" height="2" />
    <rect x="5" y="3" width="2" height="4" />
    <rect x="7" y="5" width="2" height="6" />
    <rect x="8" y="10" width="2" height="3" />
    <rect x="10" y="7" width="2" height="4" />
    <rect x="12" y="8" width="3" height="2" />
  {:else if name === "trash"}
    <rect x="6" y="1" width="4" height="2" />
    <rect x="2" y="3" width="12" height="2" />
    <rect x="3" y="5" width="2" height="9" />
    <rect x="11" y="5" width="2" height="9" />
    <rect x="3" y="13" width="10" height="2" />
    <rect x="6" y="6" width="1" height="6" />
    <rect x="9" y="6" width="1" height="6" />
  {:else if name === "pin"}
    <!-- Outline pushpin -->
    <rect x="5" y="2" width="6" height="2" />
    <rect x="5" y="4" width="2" height="4" />
    <rect x="9" y="4" width="2" height="4" />
    <rect x="3" y="8" width="10" height="2" />
    <rect x="7" y="10" width="2" height="5" />
  {:else if name === "pin-filled"}
    <!-- Filled pushpin -->
    <rect x="5" y="2" width="6" height="6" />
    <rect x="3" y="8" width="10" height="2" />
    <rect x="7" y="10" width="2" height="5" />
  {:else if name === "bell"}
    <rect x="7" y="1" width="2" height="2" />
    <rect x="5" y="3" width="6" height="2" />
    <rect x="4" y="5" width="8" height="5" />
    <rect x="2" y="10" width="12" height="2" />
    <rect x="6" y="13" width="4" height="2" />
  {:else if name === "bell-off"}
    <rect x="7" y="1" width="2" height="2" opacity="0.65" />
    <rect x="5" y="3" width="6" height="2" opacity="0.65" />
    <rect x="4" y="5" width="8" height="5" opacity="0.65" />
    <rect x="2" y="10" width="12" height="2" opacity="0.65" />
    <rect x="6" y="13" width="4" height="2" opacity="0.65" />
    <!-- diagonal slash -->
    <rect x="2" y="2" width="2" height="2" />
    <rect x="4" y="4" width="2" height="2" />
    <rect x="6" y="6" width="2" height="2" />
    <rect x="8" y="8" width="2" height="2" />
    <rect x="10" y="10" width="2" height="2" />
    <rect x="12" y="12" width="2" height="2" />
  {:else if name === "compass"}
    <rect x="5" y="1" width="6" height="2" />
    <rect x="3" y="3" width="2" height="2" />
    <rect x="11" y="3" width="2" height="2" />
    <rect x="1" y="5" width="2" height="6" />
    <rect x="13" y="5" width="2" height="6" />
    <rect x="3" y="11" width="2" height="2" />
    <rect x="11" y="11" width="2" height="2" />
    <rect x="5" y="13" width="6" height="2" />
    <!-- needle -->
    <rect x="9" y="5" width="2" height="2" />
    <rect x="7" y="7" width="2" height="2" />
    <rect x="5" y="9" width="2" height="2" opacity="0.55" />
  {:else if name === "pickaxe"}
    <!-- Minecraft-style pixel pickaxe -->
    <rect x="4" y="2" width="7" height="2" />
    <rect x="9" y="4" width="4" height="2" />
    <rect x="11" y="6" width="3" height="2" />
    <rect x="12" y="8" width="2" height="3" />
    <!-- handle -->
    <rect x="8" y="6" width="2" height="2" opacity="0.85" />
    <rect x="6" y="8" width="2" height="2" opacity="0.85" />
    <rect x="4" y="10" width="2" height="2" opacity="0.85" />
    <rect x="2" y="12" width="2" height="2" opacity="0.85" />
  {:else if name === "server"}
    <!-- Two stacked server rack blades with status LEDs -->
    <rect x="2" y="2" width="12" height="5" />
    <rect x="4" y="4" width="2" height="1" fill="#0c0e12" />
    <rect x="8" y="4" width="4" height="1" fill="#0c0e12" />
    <rect x="2" y="9" width="12" height="5" />
    <rect x="4" y="11" width="2" height="1" fill="#0c0e12" />
    <rect x="8" y="11" width="4" height="1" fill="#0c0e12" />
  {/if}
</svg>
