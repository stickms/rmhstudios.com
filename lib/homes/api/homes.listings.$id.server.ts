/**
 * RMHHomes — single listing API.
 *
 *   GET    /api/homes/listings/$id   → listing detail (+ increments views, except with `?count=0`)
 *   PATCH  /api/homes/listings/$id   → edit (full body) OR change status ({status})
 *   DELETE /api/homes/listings/$id   → delete (owner only)
 */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import * as C from '@/lib/homes/homes.contract';
import { defineHandler } from '@/lib/api/handler.server';
import { z } from 'zod';
import { refusalBody } from '@/lib/errors/codes';
import {
  getListing,
  listingAuthorId,
  updateListing,
  deleteListing,
  setListingStatus,
} from '@/lib/homes/listings.server';
import { resolveCenter } from '@/lib/homes/geo.server';
import { PROPERTY_TYPES } from '@/lib/homes/types';
import { imageAltsRefusal } from '@/lib/homes/photos';
import { listingPhotoOriginRefusal } from '@/lib/homes/photo-origin';
import type { ListingInput } from '@/lib/homes/types';

const listingInputSchema = z.object({
  listingType: z.enum(['RENT', 'SALE']),
  propertyType: z.enum(PROPERTY_TYPES as [string, ...string[]]),
  title: z.string().trim().min(3).max(120),
  description: z.string().trim().min(10).max(4000),
  price: z.number().positive().max(100_000_000),
  beds: z.number().int().min(0).max(50),
  baths: z.number().min(0).max(50),
  sqft: z.number().int().positive().max(1_000_000).nullish(),
  address: z.string().max(300).nullish(),
  city: z.string().trim().min(1).max(120),
  state: z.string().trim().min(1).max(64),
  postalCode: z.string().max(16).nullish(),
  lat: z.number().min(-90).max(90).optional(),
  lng: z.number().min(-180).max(180).optional(),
  amenities: z.array(z.string().max(60)).max(40).default([]),
  petsAllowed: z.boolean().default(false),
  availableFrom: z.string().max(40).nullish(),
  images: z.array(z.string().max(1000)).max(12).default([]),
  aiImages: z.array(z.string().max(1000)).max(12).default([]),
  // Longer than the limit still parses: the handler answers it with its own refusal code (`imageAltsRefusal`).
  imageAlts: z.array(z.string().max(4000)).max(12).optional(),
});

const statusSchema = z.object({
  status: z.enum(['ACTIVE', 'RENTED', 'SOLD', 'REMOVED']),
});

export const route = apiRoute('/api/homes/listings/$id', {
  GET: implement(C.getHomeListingApi, { auth: 'optional' }, async ({ request, params, session }) => {
    // `?count=0` is a server drawing the page: only a browser's read is a viewing.
    const counts = new URL(request.url).searchParams.get('count') !== '0';
    const listing = await getListing(params.id, session?.user.id ?? null, counts);
    if (!listing) return Response.json({ error: 'Listing not found' }, { status: 404 });
    return Response.json({ listing });
  }),

  PATCH: defineHandler(
    {
      rateLimit: {
        limit: 30,
        windowMs: 60_000,
        prefix: 'homes-edit',
        message: 'Too many requests.',
      },
    },
    async ({ request, params, session }) => {
      const body = await request.json();

      // Status-only change (mark rented/sold/active/removed).
      if (body && typeof body === 'object' && !('title' in body)) {
        const parsed = statusSchema.safeParse(body);
        if (!parsed.success) return Response.json({ error: 'Invalid status' }, { status: 400 });
        const ok = await setListingStatus(params.id, session.user.id, parsed.data.status);
        // s12-16: a moderator's removal cannot be undone by the author.
        if (ok === 'moderated') return Response.json(refusalBody('CONTENT_REMOVED_BY_MODERATOR'), { status: 409 });
        if (!ok) return Response.json({ error: 'Not found' }, { status: 404 });
        return Response.json({ ok: true });
      }

      // Full edit.
      const parsed = listingInputSchema.safeParse(body);
      if (!parsed.success) {
        return Response.json({ error: 'Please check the listing details.' }, { status: 400 });
      }
      const altsRefusal = imageAltsRefusal(parsed.data.imageAlts);
      if (altsRefusal) return Response.json(altsRefusal, { status: 400 });
      // Community listings name their author's own site photos only. The check is against the listing's author (a
      // scraped listing has none, and an edit by anyone else finds nothing), never the caller's id.
      const authorId = await listingAuthorId(params.id);
      if (!authorId || authorId !== session.user.id) return Response.json({ error: 'Not found' }, { status: 404 });
      const photoRefusal = listingPhotoOriginRefusal(parsed.data.images, authorId);
      if (photoRefusal) return Response.json(photoRefusal, { status: 400 });
      let lat = parsed.data.lat;
      let lng = parsed.data.lng;
      if (lat == null || lng == null) {
        const q = [parsed.data.address, parsed.data.city, parsed.data.state]
          .filter(Boolean)
          .join(', ');
        const center = await resolveCenter(q);
        if (!center) {
          return Response.json({ error: "We couldn't locate that address." }, { status: 400 });
        }
        lat = center.lat;
        lng = center.lng;
      }
      const input: ListingInput = {
        ...parsed.data,
        propertyType: parsed.data.propertyType as ListingInput['propertyType'],
        sqft: parsed.data.sqft ?? null,
        address: parsed.data.address ?? null,
        postalCode: parsed.data.postalCode ?? null,
        availableFrom: parsed.data.availableFrom ?? null,
        lat,
        lng,
      };
      const ok = await updateListing(params.id, session.user.id, input);
      if (!ok) return Response.json({ error: 'Not found' }, { status: 404 });
      return Response.json({ ok: true });
    },
  ),

  DELETE: implement(C.deleteHomeListingApi, {}, async ({ params, session }) => {
    const ok = await deleteListing(params.id, session.user.id);
    if (!ok) return Response.json({ error: 'Not found' }, { status: 404 });
    return Response.json({ ok: true });
  }),
});
