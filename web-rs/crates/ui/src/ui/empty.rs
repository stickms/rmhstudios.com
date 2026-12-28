use leptos::prelude::*;

/// What stands where a list would, when there is nothing in it (`components/ui/empty-state.tsx`).
#[component]
pub fn EmptyState(
    #[prop(into, optional)] title: String,
    #[prop(into, optional)] description: Option<String>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div data-slot="empty-state" class="flex flex-col items-start gap-2 py-8">
            {(!title.is_empty()).then(|| view! { <p class="t-heading text-site-text">{title}</p> })}
            {description.map(|text| view! { <p class="t-body max-w-prose text-site-text-muted">{text}</p> })}
            {children.map(|action| view! { <div class="mt-2">{action()}</div> })}
        </div>
    }
}
