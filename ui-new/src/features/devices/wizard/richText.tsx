import {Fragment, type ReactNode} from "react";

const ALLOWED = new Set(["h2", "h3", "p", "ul", "ol", "li", "div", "span", "b", "strong", "em", "br"]);

const render = (node: Node, key: number): ReactNode => {
    if (node.nodeType === Node.TEXT_NODE) {
        return node.textContent;
    }
    if (!(node instanceof Element)) {
        return null;
    }
    const tag = node.tagName.toLowerCase();
    const children = [...node.childNodes].map(render);
    if (!ALLOWED.has(tag)) {
        // Unknown elements (frames, scripts, ...) are dropped, their text is not kept either.
        return ["a", "font", "u", "small"].includes(tag) ? <Fragment key={key}>{children}</Fragment> : null;
    }
    if (tag === "br") {
        return <br key={key}/>;
    }
    const Tag = tag as "div";
    return <Tag key={key} className={node.getAttribute("class")?.includes("subline") ? "text-sm" : undefined}>{children}</Tag>;
};

/** Shows the HTML snippets of the plugin texts without ever handing the markup to the page as is. */
export const RichText = ({html}: {html: string}) => {
    const document = new DOMParser().parseFromString(html, "text/html");
    return <div className="space-y-2 text-sm text-slate-700 dark:text-slate-200 [&_h2]:text-base [&_h2]:font-semibold [&_ul]:list-disc [&_ul]:pl-5">
        {[...document.body.childNodes].map(render)}
    </div>;
};
