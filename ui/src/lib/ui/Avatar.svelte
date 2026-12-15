<script lang="ts">
  // Initials on a color derived from the email (no network lookups).
  import { hue, initials } from '../format';

  let { name, email, size = 18 }: { name: string; email: string; size?: number } = $props();
</script>

<span
  class="avatar"
  style:width="{size}px"
  style:height="{size}px"
  style:font-size="{Math.round(size * 0.42)}px"
  style:background="hsl({hue(email || name)} 45% 50%)"
  title="{name} <{email}>">{initials(name)}</span
>

<style>
  .avatar {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 22%;
    color: #fff;
    font-weight: 600;
    letter-spacing: -0.3px;
  }
</style>
