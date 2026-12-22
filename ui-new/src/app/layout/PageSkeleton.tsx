type PageSkeletonProps = {
    cards?: number
};

export const PageSkeleton = ({cards = 4}: PageSkeletonProps) => (
    <div aria-hidden className="flex animate-pulse flex-col gap-6 pt-5">
        <div className="h-10 w-64 max-w-full rounded-xl bg-line"/>
        <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
            {Array.from({length: cards}, (_, index) => <div key={index} className="h-40 rounded-2xl bg-surface"/>)}
        </div>
    </div>
);
