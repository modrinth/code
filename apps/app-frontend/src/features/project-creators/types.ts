export type ProjectCreatorMember = {
	id: string
	role: string
	is_owner: boolean
	accepted: boolean
	user: {
		id: string
		username: string
		avatar_url: string
		bio?: string | null
		created?: string
	}
}

export type ProjectCreatorOrganization = {
	id: string
	slug: string
	name: string
	icon_url: string
	avatar_url: string
	description?: string | null
	members: ProjectCreatorMember[]
}
