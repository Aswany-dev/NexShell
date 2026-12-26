import React from 'react';
import * as RadixSlider from '@radix-ui/react-slider';

interface Props {
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (value: number) => void;
  ariaLabel: string;
  className?: string;
}

export const Slider: React.FC<Props> = ({
  value,
  min,
  max,
  step = 1,
  onChange,
  ariaLabel,
  className = '',
}) => (
  <RadixSlider.Root
    className={`ui-slider ${className}`.trim()}
    value={[value]}
    min={min}
    max={max}
    step={step}
    onValueChange={(vals) => {
      if (typeof vals[0] === 'number') onChange(vals[0]);
    }}
    aria-label={ariaLabel}
  >
    <RadixSlider.Track className="ui-slider-track">
      <RadixSlider.Range className="ui-slider-range" />
    </RadixSlider.Track>
    <RadixSlider.Thumb className="ui-slider-thumb" />
  </RadixSlider.Root>
);
