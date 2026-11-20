<script lang="ts" generics="T extends string">
  interface Option {
    value: T;
    label: string;
    note: string;
  }

  interface Props {
    legend: string;
    /** Radio group name, unique on the page. */
    name: string;
    options: readonly Option[];
    value: T;
    onchange: (value: T) => void;
    /** Extra readout after an option's note, such as a measured size. */
    extra?: (value: T) => string | undefined;
  }

  let { legend, name, options, value, onchange, extra }: Props = $props();
</script>

<fieldset>
  <legend class="mb-1.5 label text-dim">{legend}</legend>
  {#each options as option (option.value)}
    {@const more = extra?.(option.value)}
    <label
      class="flex cursor-pointer items-baseline gap-2.5 border border-transparent px-2 py-1.5 hover:bg-white/5 has-checked:border-line has-checked:bg-white/6"
    >
      <input
        type="radio"
        {name}
        value={option.value}
        checked={value === option.value}
        onchange={() => onchange(option.value)}
        class="translate-y-px accent-signal"
      />
      <span class="w-14 text-sm tracking-wide">{option.label}</span>
      <span class="text-xs text-dim">
        {option.note}{#if more}
          · <span class="font-mono tabular-nums">{more}</span>{/if}
      </span>
    </label>
  {/each}
</fieldset>
