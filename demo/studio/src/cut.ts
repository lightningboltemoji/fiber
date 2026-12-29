import type React from 'react';
import type {Timeline} from './timeline';

export type CutProps = {timelines: Record<string, Timeline>};

/** A video cut from the takes of `tapes`. `duration` is in seconds. */
export type Cut = {
	id: string;
	tapes: string[];
	width: number;
	height: number;
	fps: number;
	duration: (timelines: Record<string, Timeline>) => number;
	component: React.FC<CutProps>;
};
